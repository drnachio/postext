//! Page measurements, reading direction and edition controls for import.
use super::super::{
    design::Section,
    resources::Margins,
    spreads::{Page, Side, Spread},
    story::{Direction, Orientation},
};
use super::{Conditions, Document, Finding, Layout, Map, Plan, Reporter, Severity::*, Value, editions::Editions, json};
use indexmap::IndexMap;
use std::hash::Hash;

/// Project configuration inferred before page-item placement. Coordinates of
/// the original body pages remain in points. The resulting page measures use
/// the units of the project format.
pub struct Setup<'d> {
    /// Most frequently assigned master, with source-order tie breaking.
    pub main_master: Option<&'d Spread>,
    /// Pages used to select the book's type area.
    pub body_pages: Vec<&'d Page>,
    /// Values ready to merge into the edition's extensible configuration.
    pub config: Map<String, Value>,
    pub(super) reporter: Reporter,
    pub(super) editions: Editions,
}
impl Setup<'_> {
    /// Findings known after layout and page setup.
    pub fn findings(&self) -> Vec<&Finding> {
        self.reporter.sorted()
    }
    /// Map an InDesign custom text variable to its book key.
    pub fn variable(&self, id: &str) -> Option<&str> {
        self.editions.variable(id)
    }
    /// Resolve an InDesign condition list to the book's Boolean expression.
    /// Undeclared references receive a synthetic, conversion-local flag.
    pub fn condition(&mut self, ids: &[String]) -> Option<String> {
        self.editions.when(ids)
    }
}

pub(super) fn format_name(name: &str) -> Option<&'static str> {
    Some(match name {
        "Arabic" => "decimal",
        "UpperRoman" => "upper-roman",
        "LowerRoman" => "lower-roman",
        "UpperLetters" => "upper-alpha",
        "LowerLetters" => "lower-alpha",
        _ => return None,
    })
}
pub(super) fn numbering(rep: &mut Reporter, s: &Section) -> &'static str {
    let format = format_name(&s.page_number_style).unwrap_or_else(|| {
        rep.add(
            "pageNumberStyle",
            Warning,
            "A page number style Postext does not have (padded, Kanji, Arabic letters) is set in decimal",
            Some(&s.page_number_style),
        );
        "decimal"
    });
    if s.include_prefix && !s.prefix.is_empty() {
        rep.add(
            "sectionPrefix",
            Warning,
            "A section prefix printed with the page number is not carried",
            Some(&s.prefix),
        );
    }
    format
}

fn most_common<K: Eq + Hash, V>(iter: impl IntoIterator<Item = (K, V)>) -> Option<V> {
    let mut counts = IndexMap::<K, (usize, V)>::new();
    for (key, value) in iter {
        counts.entry(key).or_insert((0, value)).0 += 1;
    }
    counts.into_values().rev().max_by_key(|v| v.0).map(|p| p.1)
}

// The exchange format rounds halfway values up, including negative lengths.
pub(super) fn rounded(n: f64, factor: f64) -> f64 {
    let v = n * factor;
    if !v.is_finite() {
        return 0.;
    }
    let lo = v.floor();
    let z = if v - lo >= 0.5 { lo + 1. } else { lo };
    if z == 0. { 0. } else { z / factor }
}
pub(super) fn mm(n: f64) -> Value {
    json!({"value":rounded(n * 25.4 / 72.,1000.),"unit":"mm"})
}
fn columns(m: &Margins, side: Option<Side>, facing: bool) -> Value {
    let n = m.column_count.max(1);
    if n == 1 {
        return json!({"layoutType":"single"});
    }
    if n > 2 {
        return json!({"layoutType":"multiple","columnCount":n,"gutterWidth":mm(m.column_gutter)});
    }
    if let (Some(side), [x0, x1, x2, x3]) = (side, &m.columns_positions[..]) {
        let (a, b, area) = (x1 - x0, x3 - x2, x3 - x0);
        if (a - b).abs() >= 6. && area > 0. {
            let right = b < a;
            let position = if !facing || side == Side::Single {
                if right { "right" } else { "left" }
            } else if (side == Side::Right) == right {
                "outer"
            } else {
                "inner"
            };
            return json!({"layoutType":"oneAndHalf","gutterWidth":mm(x2-x1),
                "sideColumnPercent":rounded((a.min(b)/area)*1000.,1.)/10.,
                "sideColumnRole":"floats","sideColumnSide":position});
        }
    }
    json!({"layoutType":"double","gutterWidth":mm(m.column_gutter)})
}
fn margins(p: &Page) -> [f64; 4] {
    let m = &p.margins;
    [m.top, m.bottom, m.left, m.right]
}
fn page_settings(doc: &Document, layout: Layout, body: &[&Page], rep: &mut Reporter) -> Map<String, Value> {
    let prefs = &doc.resources.preferences;
    let first = most_common(body.iter().map(|&p| {
        let key = margins(p).map(|x| rounded(x, 1.) as i64);
        ((key, p.margins.column_count), p)
    }))
    .or_else(|| doc.layout.pages().next());
    let (w, h) = first.map_or((prefs.page_width, prefs.page_height), |p| (p.bounds.width(), p.bounds.height()));
    let mut odd = Vec::new();
    for p in doc.layout.pages() {
        if (p.bounds.width() - w).abs() > 0.5 || (p.bounds.height() - h).abs() > 0.5 {
            odd.push(p.name.as_str())
        }
    }
    if !odd.is_empty() {
        rep.count("mixedPageSizes",Loss,"Pages of another size than the body pages are set on the book's page size: a Postext book has one page size",Some(&odd.join(", ")),odd.len());
    }
    let mut config = Map::new();
    let mut page = json!({"sizePreset":"custom","width":mm(w),"height":mm(h),"binding":if prefs.right_to_left{"right"}else{"left"}});
    if let Some(m) = first.map(|p| &p.margins).or(prefs.margins.as_ref()) {
        page["margins"] = json!({"top":mm(m.top),"bottom":mm(m.bottom),"left":mm(m.left),"right":mm(m.right),"mirror":prefs.facing_pages});
        config.insert("layout".into(), columns(m, first.map(|p| p.side), prefs.facing_pages));
        let mut different = Vec::new();
        let same = [m.top, m.bottom, m.left, m.right];
        for p in body {
            if p.margins.column_count != m.column_count
                || margins(p).into_iter().zip(same).map(|(a, b)| (a - b).abs()).sum::<f64>() > 1.
            {
                different.push(p.name.as_str())
            }
        }
        let count = different.len();
        if count > 0 {
            different.truncate(8);
            let names = different.join(", ");
            if layout == Layout::Pages {
                rep.count("mixedMarginsComposed",Info,"Pages with margins or columns of their own keep their frames where they stand: the book's margins are those most body pages have, and no composed page follows them",Some(&names),count);
            } else {
                rep.count(
                    "mixedMargins",
                    Warning,
                    "Body pages with margins or columns of their own take the margins most body pages have",
                    Some(&names),
                    count,
                );
            }
        }
    }
    let b = &prefs.bleed;
    let bleed = b.top.max(b.bottom).max(b.inside).max(b.outside);
    if bleed > 0. {
        let size = mm(bleed);
        let desc = format!("{} mm", size["value"].as_f64().unwrap_or_default());
        page["cutLines"] = json!({"enabled":false,"bleed":size});
        rep.add("bleed",Info,"The document bleed is written to page.cutLines.bleed with the crop marks switched off; switch page.cutLines.enabled on to print with bleed",Some(&desc));
    }
    let s = &prefs.slug;
    if s.top + s.bottom + s.inside + s.outside > 0. {
        rep.add("slug", Info, "The slug area is not carried", None);
    }
    if let Some(s) = doc.design.sections.first() {
        page["pageNumbering"] =
            json!({"format":numbering(rep,s),"startAt":s.page_number_start.unwrap_or(prefs.start_page_number)});
    }
    let grid = &prefs.baseline_grid;
    if grid.division > 0. {
        rep.add("baselineGrid",Info,"Postext's baseline grid is one body line from the top of the type area; the document's grid (its start and increment) is not carried",Some(&format!("{} pt from {} pt",grid.division,grid.start)));
    }
    config.insert("page".into(), page);
    config
}

impl<'d> Plan<'d> {
    /// Infer book page dimensions, direction, columns and edition controls.
    /// This step is independent of file lookup and font availability.
    pub fn setup(&self) -> Setup<'d> {
        let doc = self.doc;
        let mut reporter = self.reporter.clone();
        let top = most_common(
            doc.layout.pages().filter_map(|p| p.applied_master.as_deref().filter(|v| !v.is_empty()).map(|id| (id, id))),
        );
        let main_master = top.and_then(|id| doc.layout.master_spreads.iter().find(|m| m.id == id));
        let body_pages: Vec<_> = doc
            .layout
            .pages()
            .filter(|p| main_master.is_none_or(|m| p.applied_master.as_ref() == Some(&m.id)))
            .collect();
        let mut config = page_settings(doc, self.layout, &body_pages, &mut reporter);
        let editions = Editions::new(doc);
        editions.append(doc, self.options.conditions == Conditions::When, &mut config);
        if !self.options.master_items {
            reporter.add(
                "masterItemsOff",
                Info,
                "Master items (running heads, folios, master artwork) were left out as asked",
                None,
            );
        }
        if self.stories.iter().filter(|e| e.story.direction == Direction::Rtl).count() > self.stories.len() / 2 {
            config.insert("direction".into(), "rtl".into());
        }
        if self.layout == Layout::Flow {
            if self.main_story().is_some_and(|s| s.story.orientation == Orientation::Vertical) {
                config.entry("layout").or_insert_with(|| json!({}))["writingMode"] = "vertical-rl".into();
            } else if self.stories.iter().any(|e| e.story.orientation == Orientation::Vertical) {
                reporter.add("verticalStoryInFlow",Warning,r#"A vertical story in a horizontal flowing book is set horizontally (layout: "pages" keeps its frame vertical)"#,None);
            }
        }
        Setup { main_master, body_pages, config, reporter, editions }
    }
}

pub(super) fn directive(rep: &mut Reporter, s: &Section) -> String {
    let format = numbering(rep, s);
    let start =
        if s.continue_numbering { String::new() } else { format!(" startAt={}", s.page_number_start.unwrap_or(1.)) };
    format!(":::numbering{{format=\"{format}\"{start}}}")
}
