//! Native preflight. Walk retained geometry, with no layout, rasterization
//! or serialization. Units and ordering follow the existing print report.
mod artwork;
mod dies;
mod folds;
mod model;
mod page;
mod press;
use crate::{
    CancellationToken, Color, Page, Progress, Rect, Result, Snapshot, Stage,
    color::{OutputTransform, PrintPolicy, Separation},
    media::ImageInfo,
    runtime::Job,
    style::dim,
};
pub use model::{Check, Level, PlacedImage, PreflightIssue, PreflightReport};
use std::collections::{HashMap, HashSet};

/// Optional host hook for image metadata.
pub type ImageProbe<'a> = dyn Fn(&str) -> Option<ImageInfo> + 'a;
/// Optional host hook for ink names found by an SVG importer.
pub type InkProbe<'a> = dyn Fn(&str) -> Vec<String> + 'a;
/// Per-operation overrides. The default uses the edition's print settings
/// and inspects the headers of placed project images on demand.
#[derive(Clone, Copy)]
pub struct PreflightOptions<'a> {
    /// Explicit press transform. Without one only authored colorants can
    /// be checked numerically for ink coverage.
    pub transform: Option<&'a OutputTransform>,
    /// Force or suppress CMYK checks independently of the PDF standard.
    pub cmyk: Option<bool>,
    /// Add to zero-based physical page numbers when checking part of a book.
    pub page_offset: usize,
    /// Optional info from a host decoder. Takes precedence over file reads.
    pub image: Option<&'a ImageProbe<'a>>,
    /// Resolve file data when an image probe does not supply it.
    pub read_files: bool,
    /// Plate names in placed external SVGs. Overrides the built-in
    /// inspection of paints and `data-spot` attributes in project files.
    pub svg_inks: Option<&'a InkProbe<'a>>,
    /// Include document-level column and note rules. The 1.x interchange
    /// contract checks only local column overrides and furniture.
    pub all_rules: bool,
    /// Inspect actual emphasis and link overrides as painted. The 1.x
    /// checker uses the original paragraph color for these segments.
    pub painted_colors: bool,
}
impl Default for PreflightOptions<'_> {
    fn default() -> Self {
        Self {
            transform: None,
            cmyk: None,
            page_offset: 0,
            image: None,
            read_files: true,
            svg_inks: None,
            all_rules: false,
            painted_colors: false,
        }
    }
}
#[derive(Clone, Copy)]
struct Limits {
    enabled: bool,
    dpi: f64,
    min_ppi: f64,
    critical: f64,
    small: f64,
    rule: f64,
    safe: f64,
    snap: f64,
    office: f64,
}
impl Limits {
    fn new(v: &Snapshot) -> Self {
        let d = &v.styles.settings["print"]["preflight"];
        let dpi = v.styles.page.dpi;
        let size = |name: &str, default| dim(&d[name], dpi, v.styles.body.text.size, default);
        let min_ppi = d["minImageResolution"].as_f64().unwrap_or(300.);
        Self {
            enabled: d["enabled"] != false,
            dpi,
            min_ppi,
            critical: min_ppi.min(d["criticalImageResolution"].as_f64().unwrap_or(150.)),
            small: size("smallTextSize", dpi * 9. / 72.),
            rule: size("minRuleWidth", dpi * 0.25 / 72.),
            safe: size("safeZone", dpi * 5. / 25.4),
            snap: size("bleedSnap", dpi * 3. / 25.4),
            office: size("minOfficeMargin", 0.),
        }
    }
    fn mm(self, v: f64) -> f64 {
        (v / self.dpi * 25.4 * 10.).round() / 10.
    }
    fn pt(self, v: f64, d: f64) -> f64 {
        (v / self.dpi * 72. * d).round() / d
    }
}
struct Scan<'a> {
    view: &'a Snapshot,
    options: PreflightOptions<'a>,
    limits: Limits,
    print: &'a PrintPolicy,
    cmyk: bool,
    report: PreflightReport,
    office: Vec<PreflightIssue>,
    images: HashMap<String, ImageInfo>,
    mismatch: HashSet<String>,
    foreign: HashSet<String>,
    colors: HashMap<Color, usize>,
    ordered: Vec<Color>,
    used: HashSet<String>,
    white: Vec<(String, Color, usize)>,
    svg: Vec<(String, String)>,
}
impl Snapshot {
    /// Check the current edition without making any changes to it.
    pub fn preflight(&self) -> Result<PreflightReport> {
        self.preflight_with(&PreflightOptions::default(), &CancellationToken::new(), |_| {})
    }
    /// Check this snapshot in page order. Cancelling discards the partial report.
    pub fn preflight_with(
        &self,
        options: &PreflightOptions<'_>,
        cancel: &CancellationToken,
        mut progress: impl FnMut(Progress<'_>),
    ) -> Result<PreflightReport> {
        let mut job = Job { cancel, pass: 1, report: &mut progress };
        let count = self.page_count();
        job.send(Stage::Preflight, 0, Some(count))?;
        options.page_offset.checked_add(count).ok_or(crate::Error::Limit("preflight page offset"))?;
        let mut scan = Scan::new(self, *options);
        let limits = scan.limits;
        let mut mixed = None;
        let base = self.page(0).map(|p| p.bounds);
        for (i, p) in self.pages().enumerate() {
            if limits.enabled {
                scan.page(p, cancel)?;
                scan.compare_size(p, base, &mut mixed);
            } else {
                for (transform, img) in p.image_placements() {
                    scan.image(p, img, transform, None)?
                }
            }
            job.send(Stage::Preflight, i + 1, Some(count))?;
        }
        if limits.enabled {
            scan.finish_pages(mixed, cancel)?;
            for page in self.pages() {
                cancel.check()?;
                scan.folds(page);
            }
            scan.report.issues.append(&mut scan.office);
            if scan.cmyk {
                scan.plates(cancel)?
            }
        }
        job.send(Stage::Complete, count, Some(count))?;
        Ok(scan.report)
    }
}
impl<'a> Scan<'a> {
    fn new(view: &'a Snapshot, options: PreflightOptions<'a>) -> Self {
        let limits = Limits::new(view);
        let print = view.styles.print();
        Self {
            view,
            options,
            limits,
            print,
            cmyk: options.cmyk.unwrap_or(print.standard != "none"),
            report: PreflightReport::default(),
            office: vec![],
            images: HashMap::new(),
            mismatch: HashSet::new(),
            foreign: HashSet::new(),
            colors: HashMap::new(),
            ordered: vec![],
            used: HashSet::new(),
            white: vec![],
            svg: vec![],
        }
    }

    fn compare_size(&self, p: &Page, base: Option<Rect>, mixed: &mut Option<PreflightIssue>) {
        let limits = self.limits;
        if let Some(b) = base
            && mixed.is_none()
            && ((p.bounds.width - b.width).abs() > 0.5 || (p.bounds.height - b.height).abs() > 0.5)
        {
            let size = |r: Rect| [limits.mm(r.width), limits.mm(r.height)];
            *mixed = Some(PreflightIssue::new(
                Check::MixedPageSizes { page: size(p.bounds), document: size(b) },
                Level::Warning,
                p.index + self.options.page_offset,
            ));
        }
    }

    fn finish_pages(&mut self, mixed: Option<PreflightIssue>, cancel: &CancellationToken) -> Result<()> {
        if self.cmyk {
            self.press()
        }
        self.report.issues.extend(mixed);
        self.unknown_dies();
        for p in self.view.pages() {
            self.dies(p, cancel)?
        }
        Ok(())
    }

    fn color(&mut self, c: Color, p: &Page, r: Option<Rect>) -> usize {
        let c = c.opaque();
        let page = self.options.page_offset + p.index;
        if let Some(Separation::Spot(s)) = self.print.authored(c) {
            self.used.insert(s.name.clone());
            if s.finish.is_some_and(|(k, _)| k == "white")
                && (p.background.a == 0 || [p.background.r, p.background.g, p.background.b].iter().all(|&x| x >= 248))
                && !self.white.iter().any(|(name, _, _)| *name == s.name)
            {
                self.white.push((s.name.clone(), c, page))
            }
            return 1;
        }
        if let Some(&n) = self.colors.get(&c) {
            return n;
        }
        self.ordered.push(c);
        let n = if let Some(sep) = self.print.process(c, self.options.transform) {
            let coverage = crate::color::coverage(sep);
            if self.cmyk && coverage > self.print.ink_limit + 0.5 + 1e-10 {
                self.report.issues.push(
                    PreflightIssue::new(
                        Check::InkLimit { color: c.hex(), coverage: coverage.round(), limit: self.print.ink_limit },
                        Level::Warning,
                        page,
                    )
                    .at(r, None),
                )
            }
            sep.iter().filter(|&&v| v > 0.005).count()
        } else if c.r == c.g && c.g == c.b {
            1
        } else {
            3
        };
        self.colors.insert(c, n);
        n
    }
}
