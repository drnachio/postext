use crate::{Color, Diagnostic, Rect, SourceRange};
use serde_json::{Value, json};

/// Severity in the public print report.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Level {
    /// Production information, such as a named separation.
    Info,
    /// Requires operator review.
    Warning,
    /// A serious production problem.
    Critical,
}
impl Level {
    /// Spelling used by the public interchange contract.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Critical => "critical",
        }
    }
}

/// An actual occurrence, not a catalog entry. A photograph may have
/// different resolution on each of its pages.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedImage {
    /// Key in the document provider.
    pub file: String,
    /// Figure identifier.
    pub resource: String,
    /// Physical page number from zero, including any requested offset.
    pub page: usize,
    /// Visible destination in page pixels.
    pub bounds: Rect,
    /// Lower of the horizontal and vertical visible resolutions.
    pub ppi: f64,
}
impl PlacedImage {
    /// Compatibility representation of a placed image.
    pub fn to_value(&self) -> Value {
        json!({"fileId":self.file,"resourceId":self.resource,"pageIndex":self.page,"ppi":self.ppi,
        "width":self.bounds.width,"height":self.bounds.height})
    }
}
/// A finding with typed measurements. Distances are millimeters, rule and
/// text sizes are points, and ink coverage is a percentage.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Check {
    /// The decoded dimensions disagree with the declaration by more than one pixel.
    DeclaredPixelsMismatch {
        /// Manifest width and height in pixels.
        declared: (u32, u32),
        /// File width and height in pixels.
        actual: (u32, u32),
    },
    /// Effective resolution after cropping and placement.
    LowImageResolution {
        /// Measured resolution rounded to the closest pixel per inch.
        ppi: f64,
        /// Press requirement.
        minimum: f64,
    },
    /// An RGB bitmap was placed on a CMYK job.
    RgbImage {
        /// Whether conversion is requested.
        converted: bool,
    },
    /// A tagged four-component JPEG needs a different output profile.
    CmykImageForeign(String),
    /// Rule below the minimum width.
    ThinRule {
        /// Actual thickness in points.
        width: f64,
        /// Requested thickness in points.
        minimum: f64,
        /// Swatch.
        color: Color,
    },
    /// Small characters relying on registration of multiple plates.
    SmallProcessText {
        /// Em size in points.
        size: f64,
        /// Number of active plates.
        inks: usize,
        /// Display color.
        color: Color,
        /// First offending segment.
        text: String,
    },
    /// Total area coverage exceeds the selected limit.
    InkLimit {
        /// Hex swatch or "rich-black".
        color: String,
        /// Measured percentage.
        coverage: f64,
        /// Permitted percentage.
        limit: f64,
    },
    /// Used named colorants.
    SpotInks(Vec<String>),
    /// Several incompatible declarations of one ink.
    SpotInkConflict(String),
    /// A plate name has special meaning or exceeds a PDF limit.
    SpotInkName {
        /// Original label.
        ink: String,
        /// Stable problem code.
        problem: &'static str,
        /// Replacement for output.
        written: String,
    },
    /// A placed SVG calls for a plate without a definition.
    SpotInkUndefined(String),
    /// Different spellings of the same normalized name.
    SpotInkSimilar(Vec<String>),
    /// Press finish and resolved sheen of a used spot color.
    SpotInkFinish {
        /// Plate name.
        ink: String,
        /// Finish kind.
        finish: &'static str,
        /// Optional sheen.
        sheen: Option<&'static str>,
    },
    /// White underprint and varnish order.
    InkPressOrder {
        /// Inks to print first.
        first: Vec<String>,
        /// Inks to print last.
        last: Vec<String>,
    },
    /// White ink over white stock.
    WhiteInkOnWhite {
        /// Plate name.
        ink: String,
        /// Display swatch.
        color: Color,
    },
    /// Overprinting a blank process color would make it disappear.
    OverprintWhite(Color),
    /// Restricted plate job.
    PlatesJob {
        /// Active plates.
        plates: Vec<String>,
        /// Subset used for images.
        images: Vec<String>,
    },
    /// A selected plate has no definition.
    PlateUndefined(String),
    /// Named colorant outside the selected plates.
    OffPlateInk {
        /// Name of the missing plate.
        ink: String,
        /// Best achievable CIE76 distance when a transform is available.
        delta_e: Option<f64>,
    },
    /// Authored CMYK needs channels unavailable on this press.
    OffPlateCmyk {
        /// Display swatch.
        color: Color,
        /// Missing channels.
        channels: Vec<&'static str>,
        /// Best achievable CIE76 distance when a transform is available.
        delta_e: Option<f64>,
    },
    /// Out-of-gamut RGB in a restricted ink job.
    OffPlateColor {
        /// Display swatch.
        color: Color,
        /// Best achievable CIE76 distance.
        delta_e: f64,
    },
    /// Live text too close to a trim edge.
    SafeZone {
        /// Actual clearance.
        distance: f64,
        /// Target clearance.
        minimum: f64,
        /// Text excerpt.
        text: String,
    },
    /// Artwork almost, but not quite, touching trim.
    NearTrim {
        /// Distance to trim.
        gap: f64,
        /// Physical edge.
        edge: &'static str,
    },
    /// Closest item of a given kind within the printer margin.
    OfficeMargin {
        /// Layout area such as header, footer or text.
        element: &'static str,
        /// Object type such as rule, text or image.
        part: &'static str,
        /// Closest edge.
        edge: &'static str,
        /// Actual clearance.
        distance: f64,
        /// Requested clearance.
        minimum: f64,
        /// Short excerpt.
        text: Option<String>,
        /// Design or resource identifier.
        id: Option<String>,
    },
    /// Text in the way of a cut, or closer to it than its hole asks for.
    DieCutText {
        /// Id of the die.
        die: String,
        /// Distance to the edge, 0 when the text is cut.
        distance: f64,
        /// Short excerpt.
        text: String,
    },
    /// A hole that comes close to the trimmed edge, or runs past it.
    DieCutTrim {
        /// Id of the die.
        die: String,
        /// Distance to the trim, below 0 past it.
        distance: f64,
    },
    /// A hole that reaches the binding.
    DieCutGutter(String),
    /// A die that no shape defines. Nothing is cut there.
    DieCutUnknown(String),
    /// The nearest text touching or approaching a fold.
    FoldText {
        /// Short line excerpt.
        text: String,
        /// Distance from the line to the fold.
        distance: f64,
    },
    /// A relief die near the edge of the trimmed sheet.
    ReliefTrim {
        /// The kind of relief plate.
        process: crate::vdt::Relief,
        /// Id of the design element.
        source: String,
        /// Distance to trim. Negative for a die crossing the edge.
        distance: f64,
    },
    /// A relief die near a fold.
    ReliefFold {
        /// The kind of relief plate.
        process: crate::vdt::Relief,
        /// Id of the design element.
        source: String,
        /// Distance to the fold, zero when touching or crossing it.
        distance: f64,
    },
    /// First page with different trim dimensions.
    MixedPageSizes {
        /// Actual width and height in millimeters.
        page: [f64; 2],
        /// First page width and height in millimeters.
        document: [f64; 2],
    },
}

/// Geometry and source identity of one print issue.
#[derive(Clone, Debug, PartialEq)]
pub struct PreflightIssue {
    /// Severity.
    pub severity: Level,
    /// Zero-based physical page, including any offset.
    pub page: usize,
    /// Bounds in page coordinates when the issue is local.
    pub rect: Option<Rect>,
    /// Original chapter and offsets in both units.
    pub source: Option<SourceRange>,
    /// File key for media checks.
    pub file: Option<String>,
    /// Figure identifier for media checks.
    pub resource: Option<String>,
    /// Cause and measurements.
    pub check: Check,
}
impl PreflightIssue {
    pub(super) fn new(check: Check, severity: Level, page: usize) -> Self {
        Self { check, severity, page, rect: None, source: None, file: None, resource: None }
    }
    pub(super) fn at(mut self, rect: Option<Rect>, source: Option<SourceRange>) -> Self {
        self.rect = rect;
        self.source = source;
        self
    }
    pub(super) fn media(mut self, file: &str, id: &str) -> Self {
        self.file = Some(file.to_owned());
        self.resource = Some(id.to_owned());
        self
    }
    /// Stable camel-case issue name used by Postext integrations.
    pub fn kind(&self) -> &'static str {
        match self.check {
            Check::DeclaredPixelsMismatch { .. } => "declaredPixelsMismatch",
            Check::LowImageResolution { .. } => "lowImageResolution",
            Check::RgbImage { .. } => "rgbImage",
            Check::CmykImageForeign(_) => "cmykImageForeign",
            Check::ThinRule { .. } => "thinRule",
            Check::SmallProcessText { .. } => "smallProcessText",
            Check::InkLimit { .. } => "inkLimit",
            Check::SpotInks(_) => "spotInks",
            Check::SpotInkConflict(_) => "spotInkConflict",
            Check::SpotInkName { .. } => "spotInkName",
            Check::SpotInkUndefined(_) => "spotInkUndefined",
            Check::SpotInkSimilar(_) => "spotInkSimilar",
            Check::SpotInkFinish { .. } => "spotInkFinish",
            Check::InkPressOrder { .. } => "inkPressOrder",
            Check::WhiteInkOnWhite { .. } => "whiteInkOnWhite",
            Check::OverprintWhite(_) => "overprintWhite",
            Check::PlatesJob { .. } => "platesJob",
            Check::PlateUndefined(_) => "plateUndefined",
            Check::OffPlateInk { .. } => "offPlateInk",
            Check::OffPlateCmyk { .. } => "offPlateCmyk",
            Check::OffPlateColor { .. } => "offPlateColor",
            Check::SafeZone { .. } => "safeZone",
            Check::NearTrim { .. } => "nearTrim",
            Check::OfficeMargin { .. } => "officeMargin",
            Check::DieCutText { .. } => "dieCutText",
            Check::DieCutTrim { .. } => "dieCutTrim",
            Check::DieCutGutter(_) => "dieCutGutter",
            Check::DieCutUnknown(_) => "dieCutUnknown",
            Check::FoldText { .. } => "foldText",
            Check::ReliefTrim { .. } => "reliefTrim",
            Check::ReliefFold { .. } => "reliefFold",
            Check::MixedPageSizes { .. } => "mixedPageSizes",
        }
    }
    /// Project this single issue onto the existing interchange shape. Direct
    /// consumers can use the typed fields and retain chapter identity.
    pub fn to_value(&self) -> Value {
        use Check::*;
        let mut v = match &self.check {
            DeclaredPixelsMismatch { declared: d, actual: a } => {
                json!({"declared":{"width":d.0,"height":d.1},"actual":{"width":a.0,"height":a.1}})
            }
            LowImageResolution { ppi, minimum } => json!({"ppi":ppi,"minimum":minimum}),
            RgbImage { converted } => json!({"converted":converted}),
            CmykImageForeign(p) => json!({"profile":p}),
            ThinRule { width, minimum, color } => json!({"widthPt":width,"minimumPt":minimum,"color":color.hex()}),
            SmallProcessText { size, inks, color, text } => {
                json!({"sizePt":size,"inks":inks,"color":color.hex(),"text":text})
            }
            InkLimit { color, coverage, limit } => json!({"color":color,"coverage":coverage,"limit":limit}),
            SpotInks(a) | SpotInkSimilar(a) => json!({"inks":a}),
            SpotInkConflict(ink) | SpotInkUndefined(ink) => json!({"ink":ink}),
            SpotInkName { ink, problem, written } => json!({"ink":ink,"problem":problem,"written":written}),
            SpotInkFinish { ink, finish, sheen } => json!({"ink":ink,"finish":finish,"sheen":sheen}),
            InkPressOrder { first, last } => json!({"first":first,"last":last}),
            WhiteInkOnWhite { ink, color } => json!({"ink":ink,"color":color.hex()}),
            OverprintWhite(c) => json!({"color":c.hex()}),
            PlatesJob { plates, images } => json!({"plates":plates,"images":images}),
            PlateUndefined(plate) => json!({"plate":plate}),
            OffPlateInk { ink, delta_e } => json!({"ink":ink,"deltaE":delta_e}),
            OffPlateCmyk { color, channels, delta_e } => {
                json!({"color":color.hex(),"channels":channels,"deltaE":delta_e})
            }
            OffPlateColor { color, delta_e } => json!({"color":color.hex(),"deltaE":delta_e}),
            SafeZone { distance, minimum, text } => json!({"distanceMm":distance,"safeZoneMm":minimum,"text":text}),
            NearTrim { gap, edge } => json!({"gapMm":gap,"edge":edge}),
            OfficeMargin { element, part, edge, distance, minimum, text, id } => {
                json!({"element":element,"part":part,"edge":edge,"distanceMm":distance,"marginMm":minimum,"text":text,"elementId":id})
            }
            DieCutText { die, distance, text } => json!({"die":die,"distanceMm":distance,"text":text}),
            DieCutTrim { die, distance } => json!({"die":die,"distanceMm":distance}),
            DieCutGutter(die) | DieCutUnknown(die) => json!({"die":die}),
            FoldText { text, distance } => json!({"text":text,"distanceMm":distance}),
            ReliefTrim { process, source, distance } | ReliefFold { process, source, distance } => {
                let name = match process {
                    crate::vdt::Relief::Emboss => "emboss",
                    crate::vdt::Relief::Deboss => "deboss",
                };
                json!({"process":name,"source":source,"distanceMm":distance})
            }
            MixedPageSizes { page, document } => {
                json!({"pageSizeMm":{"width":page[0],"height":page[1]},"documentSizeMm":{"width":document[0],"height":document[1]}})
            }
        };
        v.as_object_mut().unwrap().retain(|_, x| !x.is_null());
        v["kind"] = self.kind().into();
        v["severity"] = self.severity.as_str().into();
        v["pageIndex"] = self.page.into();
        if let Some(b) = self.rect {
            v["rect"] = json!({"x":b.x,"y":b.y,"width":b.width,"height":b.height})
        }
        if let Some(s) = self.source {
            v["sourceStart"] = s.start.utf16.into();
            v["sourceEnd"] = s.end.utf16.into()
        }
        if let Some(f) = &self.file {
            v["fileId"] = f.as_str().into()
        }
        if let Some(id) = &self.resource {
            v["resourceId"] = id.as_str().into()
        }
        v
    }
}

/// Results for one immutable snapshot.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct PreflightReport {
    /// Ordered public findings.
    pub issues: Vec<PreflightIssue>,
    /// Resolution for each bitmap placement, including when checks are disabled.
    pub images: Vec<PlacedImage>,
    /// Checks limited by unavailable or unrecognized file data.
    pub diagnostics: Vec<Diagnostic>,
}
impl PreflightReport {
    /// Whether a critical finding was emitted.
    pub fn has_critical(&self) -> bool {
        self.issues.iter().any(|i| i.severity == Level::Critical)
    }
}
