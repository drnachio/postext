//! Page checks on the coordinates and grouping of the interchange tree.
//! Read one sheet at a time. Image, colour, rule, margin and press policies
//! are the same ones used for typed preflight on the physical pages.
mod design;
mod words;

use super::{Check, Color, Level, Margin, Margins, PreflightIssue, Rect, Result, Scan, State, closest, excerpt};
use crate::preflight::folds::Folds;
use crate::{CancellationToken, PreflightOptions, Snapshot, preflight::artwork::Picture, tree::value::Value};
use serde_json::Value as Finding;
use std::collections::{HashMap, HashSet};

fn items(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or_default()
}
fn rect(v: &Value) -> Rect {
    Rect::new(number(&v["x"]), number(&v["y"]), number(&v["width"]), number(&v["height"]))
}
fn color(v: &Value) -> Option<Color> {
    v.as_str().and_then(Color::from_hex).filter(|c| c.a != 0)
}

/// These offsets are those of the displayed element. A generated line
/// can have a start without an end or no source in the manuscript at all.
#[derive(Clone, Copy, Default)]
struct Source(Option<u64>, Option<u64>);
impl Source {
    fn of(v: &Value) -> Self {
        Self(v["sourceStart"].as_u64(), v["sourceEnd"].as_u64())
    }
    fn put(self, v: &mut Finding) {
        if let Some(start) = self.0 {
            v["sourceStart"] = start.into();
            if let Some(end) = self.1 {
                v["sourceEnd"] = end.into();
            }
        }
    }
}

struct Bitmap<'a> {
    id: &'a str,
    pixels: Option<(u32, u32)>,
}
fn pictures(view: &Snapshot) -> HashMap<&str, Bitmap<'_>> {
    let mut files = HashMap::new();
    for r in view.document().resources() {
        let b = &r.metadata()["bitmap"];
        if let Some(id) = b["fileId"].as_str() {
            let dimension = |name: &str| b[name].as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| *n > 0);
            let pixels = dimension("width").zip(dimension("height"));
            files.entry(id).or_insert(Bitmap { id: r.id(), pixels });
        }
    }
    files
}

struct Sheet<'a, 'b, 'c> {
    scan: &'a mut Scan<'b>,
    files: &'a HashMap<&'b str, Bitmap<'b>>,
    state: State<'c>,
    margins: Margins<'c, Source>,
    folds: Folds<Source>,
    sources: Vec<(usize, Source)>,
    flow: bool,
    press: bool,
}

impl Snapshot {
    /// Findings for a host displaying the interchange tree. Page indices
    /// include `options.page_offset`. A desktop-printer job asks only
    /// for the nearest content to the paper edges.
    ///
    /// The typed physical-sheet report remains available through
    /// [Self::preflight_with]. This projection follows the grouping,
    /// axes and text ranges of [Self::document_tree] without retaining it.
    pub fn tree_preflight(
        &self,
        options: &PreflightOptions<'_>,
        office_only: bool,
        cancel: &CancellationToken,
    ) -> Result<Vec<Finding>> {
        cancel.check()?;
        options.page_offset.checked_add(self.page_count()).ok_or(crate::Error::Limit("preflight page offset"))?;
        let mut scan = Scan::new(self, *options);
        let limits = scan.limits;
        let mut out = Vec::new();
        if !limits.enabled || (office_only && limits.office <= 0.) {
            return Ok(out);
        }
        let base = self.page(0).map(|p| p.bounds);
        let inset = self.page(0).map_or(0., |p| p.trim.x - p.bounds.x);
        let files = pictures(self);
        let mut mixed = None;
        let mut office = Vec::new();
        let mut folds = Vec::new();
        for (page, v) in self.sheet_values() {
            cancel.check()?;
            let number = page.index + options.page_offset;
            let flow = !v["flow"].is_null();
            let trim = Rect::new(inset, inset, page.bounds.width - 2. * inset, page.bounds.height - 2. * inset);
            let mut sheet = Sheet {
                scan: &mut scan,
                files: &files,
                state: State { page, number, limits, small: HashSet::new(), trim },
                margins: Margins::new(trim, limits),
                folds: Folds::new(page, limits),
                sources: Vec::new(),
                flow,
                press: !office_only,
            };
            sheet.walk(&v)?;
            sheet.margins.finish(number, |issue, source| {
                let mut row = issue.to_value();
                source.put(&mut row);
                office.push(row);
            });
            if !office_only {
                sheet.folds.finish(page, number, |issue, source| {
                    let mut row = issue.to_value();
                    source.put(&mut row);
                    folds.push(row);
                });
            }
            let sources = sheet.sources;
            let before = out.len();
            out.extend(scan.report.issues.drain(..).map(|i| i.to_value()));
            for (index, source) in sources {
                source.put(&mut out[before + index]);
            }
            scan.compare_size(page, base, &mut mixed);
        }
        if !office_only {
            scan.finish_pages(mixed, cancel)?;
            out.extend(scan.report.issues.drain(..).map(|i| i.to_value()));
        }
        out.extend(folds);
        out.extend(office);
        if !office_only && scan.cmyk {
            scan.plates(cancel)?;
            out.extend(scan.report.issues.iter().map(PreflightIssue::to_value));
        }
        Ok(out)
    }
}

impl<'c> Sheet<'_, '_, 'c> {
    fn walk(&mut self, page: &'c Value) -> Result<()> {
        for column in items(&page["columns"]) {
            for block in items(&column["blocks"]) {
                self.block(block, "text")?;
            }
        }
        for block in items(&page["floats"]) {
            self.block(block, "text")?;
        }
        for block in items(&page["marginNotes"]) {
            self.block(block, "marginNote")?;
        }
        let column_rule = &page["columnRule"];
        if self.press && &column_rule["enabled"] == true && items(&page["columns"]).len() > 1 {
            self.rule(number(&column_rule["lineWidthPx"]), &column_rule["color"], rect(&page["contentArea"]));
        }
        for name in ["header", "footer", "openerBand", "lineNumbers"] {
            self.slot(&page[name], name)?;
        }
        self.slot(&page["composed"]["decoration"], "decoration")?;
        if self.press {
            self.comic(&page["comic"])?;
        }
        Ok(())
    }

    fn issue(&mut self, check: Check, bounds: Option<Rect>, source: Source) {
        let at = self.scan.report.issues.len();
        self.scan.report.issues.push(PreflightIssue::new(check, Level::Warning, self.state.number).at(bounds, None));
        self.sources.push((at, source));
    }

    fn rule(&mut self, width: f64, v: &Value, r: Rect) {
        if let Some(c) = color(v) {
            self.scan.rule(&self.state, width, c.opaque(), r);
        }
    }

    fn near(&mut self, r: Rect) {
        if !self.flow {
            self.scan.near(&self.state, r);
        }
    }

    fn coverage(&mut self, v: &Value, bounds: Option<Rect>) {
        if self.scan.cmyk
            && let Some(c) = color(v)
        {
            self.scan.color(c.opaque(), self.state.page, bounds);
        }
    }

    fn image(
        &mut self,
        file: &Value,
        id: Option<&str>,
        bounds: Rect,
        size: [f64; 2],
        crop: &Value,
        source: Source,
    ) -> Result<()> {
        let Some(file) = file.as_str().filter(|s| !s.is_empty()) else { return Ok(()) };
        let declared = self.files.get(file);
        let id = id.or_else(|| declared.filter(|b| b.pixels.is_some()).map(|b| b.id)).unwrap_or_default();
        let image = Picture {
            id,
            file,
            bounds,
            size,
            crop: crop.is_object().then(|| rect(crop)),
            pixels: declared.and_then(|b| b.pixels),
        };
        let start = self.scan.report.issues.len();
        self.scan.picture(self.state.page, image, None)?;
        for (i, issue) in self.scan.report.issues.iter_mut().enumerate().skip(start) {
            if id.is_empty() {
                issue.resource = None;
            }
            self.sources.push((i, source));
        }
        Ok(())
    }
}
