//! What the words set on pictures cannot do as written: points that the
//! picture does not have, words without room and labels that meet.
use crate::{Point, Rect, Snapshot, SourceRange, Transform, vdt::PictureLabel};
use serde_json::Value;
use std::{collections::BTreeSet, sync::Arc};

/// Part of a line box, at its top and at its foot, that holds no ink.
const BLANK: f64 = 0.12;
/// Part of the height of a line that two labels may share.
const SHARED: f64 = 0.12;
/// Least shared depth that counts, in pixels.
const LEAST: f64 = 0.25;

/// What another label is over.
#[derive(Clone, Debug, PartialEq)]
pub enum LabelNeighbour {
    /// An earlier label of the figure.
    Label {
        /// Its words.
        text: Arc<str>,
        /// The point it stands at.
        anchor: Option<Arc<str>>,
    },
    /// A symbol of the picture, which one of its `avoid` zones marks. They
    /// count from one.
    Symbol(usize),
}

/// What is wrong with the labels of a figure.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum LabelConcern {
    /// The picture has no such point, so the label is not drawn.
    UnknownAnchor {
        /// The name it gives.
        anchor: Arc<str>,
        /// The names of the picture.
        known: Vec<Arc<str>>,
    },
    /// The words are wider than their measure at the least size allowed.
    Overflow {
        /// The words.
        text: Arc<str>,
        /// The point the label stands at.
        anchor: Option<Arc<str>>,
        /// The measure in percent of the picture.
        percent: f64,
        /// The size as a part of the authored one.
        scale: f64,
    },
    /// The label runs onto another one or onto a symbol of the picture.
    Overlap {
        /// The words.
        text: Arc<str>,
        /// The point the label stands at.
        anchor: Option<Arc<str>>,
        /// The first of the others.
        with: LabelNeighbour,
        /// How many it meets.
        count: usize,
    },
    /// A point with a label style at which the figure says nothing.
    Unlabelled {
        /// The point.
        anchor: Arc<str>,
        /// The style it names.
        style: Arc<str>,
    },
}

impl LabelConcern {
    /// The name of the finding in the 1.x report.
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownAnchor { .. } => "labelAnchorUnknown",
            Self::Overflow { .. } => "labelOverflow",
            Self::Overlap { .. } => "labelOverlap",
            Self::Unlabelled { .. } => "anchorUnlabelled",
        }
    }
}

/// One thing to look at in the labels of a figure.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelNotice {
    /// What is wrong.
    pub concern: LabelConcern,
    /// The picture.
    pub resource: Arc<str>,
    /// The label, or the figure for a point without one.
    pub source: SourceRange,
    /// Zero-based physical page.
    pub page: usize,
}

type Quad = [Point; 4];

fn quad(r: Rect, to: Transform) -> Quad {
    [Point::new(r.x, r.y), Point::new(r.right(), r.y), Point::new(r.right(), r.bottom()), Point::new(r.x, r.bottom())]
        .map(|p| to.apply(p))
}

/// What a label covers on its picture: its plate, or the ink of each line.
fn shapes(label: &PictureLabel) -> Vec<Quad> {
    let to = label.placement(Point::ZERO);
    if let Some((area, _)) = &label.plate {
        return vec![quad(*area, to)];
    }
    let boxes = label.lines.iter().map(|l| (l.bounds, l.line.writing.vertical()));
    boxes
        .filter(|(b, _)| b.width > 0. && b.height > 0.)
        .map(|(b, vertical)| {
            let ink = if vertical {
                Rect::new(b.x + b.width * BLANK, b.y, b.width * (1. - 2. * BLANK), b.height)
            } else {
                Rect::new(b.x, b.y + b.height * BLANK, b.width, b.height * (1. - 2. * BLANK))
            };
            quad(ink, to)
        })
        .collect()
}

/// The shortest push that separates two convex shapes, zero when they do
/// not meet.
fn depth(a: &Quad, b: &Quad) -> f64 {
    let mut least = f64::INFINITY;
    for shape in [a, b] {
        for (i, p) in shape.iter().enumerate() {
            let q = shape[(i + 1) % shape.len()];
            let (nx, ny) = (q.y - p.y, p.x - q.x);
            let length = nx.hypot(ny);
            if length < 1e-12 {
                continue;
            }
            let span = |shape: &Quad| {
                shape
                    .iter()
                    .map(|p| (p.x * nx + p.y * ny) / length)
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |s, d| (s.0.min(d), s.1.max(d)))
            };
            let (a, b) = (span(a), span(b));
            let shared = a.1.min(b.1) - a.0.max(b.0);
            if shared <= 0. {
                return 0.;
            }
            least = least.min(shared);
        }
    }
    if least.is_finite() { least } else { 0. }
}

/// The height of the lowest line.
fn height(label: &PictureLabel) -> f64 {
    let size = |l: &crate::PlacedLine| if l.line.writing.vertical() { l.bounds.width } else { l.bounds.height };
    label.lines.iter().map(size).fold(f64::INFINITY, f64::min)
}

fn meet(a: &[Quad], b: &[Quad], height: f64) -> bool {
    let tolerance = (SHARED * height).max(LEAST);
    a.iter().any(|a| b.iter().any(|b| depth(a, b) > tolerance))
}

/// The first words of a label.
fn short(label: &PictureLabel) -> Arc<str> {
    let words = label.text.value.split_whitespace().collect::<Vec<_>>().join(" ");
    match words.char_indices().nth(40) {
        Some((at, _)) => words[..at].into(),
        None => words.into(),
    }
}

impl Snapshot {
    /// Where a figure writes the words of one of its labels.
    pub fn label_source(&self, figure: crate::BlockId, index: usize) -> Option<SourceRange> {
        let block = self.chapters.get(figure.chapter)?.parsed.block(figure.index)?;
        let words = block.figure.as_ref()?.labels.get(index)?.words.clone();
        self.source_units(figure, words)
    }

    /// What the labels of the figures cannot do as written, by page.
    pub fn label_notices(&self) -> Vec<LabelNotice> {
        let mut out = vec![];
        let mut seen = BTreeSet::new();
        if self.chapters.iter().all(|c| c.parsed.labels.is_none()) {
            return out;
        }
        let styles = self.styles().templates().label_styles();
        for page in self.pages() {
            for f in page.fragments.iter() {
                let Some(crate::vdt::Object::Image(image)) = f.object.as_deref() else { continue };
                let Some(labels) = image.labels.as_deref() else { continue };
                if !seen.insert((labels.owner, image.id.clone())) {
                    continue;
                }
                let resource = self.document().resource(&image.id);
                let none = Value::Null;
                let data = resource.map_or(&none, |r| r.metadata());
                let anchors = crate::style::array(&data["anchors"]);
                let find = |name: &str| anchors.iter().find(|a| a["id"] == name);
                let figure = self.chapters.get(labels.owner.chapter).and_then(|c| c.parsed.block(labels.owner.index));
                let authored = figure.and_then(|b| b.figure.as_ref()).map_or(&[][..], |f| &f.labels);
                let mut tell = |concern, index: Option<usize>| {
                    let source = match index {
                        Some(i) => self.label_source(labels.owner, i),
                        None => self.source(f.block),
                    };
                    let resource = image.id.clone();
                    out.extend(source.map(|source| LabelNotice { concern, resource, source, page: page.index }));
                };
                let mut used = BTreeSet::new();
                for (i, label) in authored.iter().enumerate() {
                    let crate::markup::LabelSite::Anchor(name) = &label.site else { continue };
                    used.insert(&**name);
                    if find(name).is_none() {
                        let known = anchors.iter().filter_map(|a| a["id"].as_str()).map(Arc::from).collect();
                        tell(LabelConcern::UnknownAnchor { anchor: name.clone(), known }, Some(i));
                    }
                }
                for label in labels.items.iter().filter(|l| l.overflow) {
                    let width = label
                        .lines
                        .first()
                        .filter(|l| l.line.is_on_path())
                        .map(|l| l.line.measure / image.destination().width.max(1.))
                        .or_else(|| label.anchor.as_deref().and_then(|a| find(a)?["width"].as_f64()))
                        .unwrap_or(0.);
                    let concern = LabelConcern::Overflow {
                        text: short(label),
                        anchor: label.anchor.clone(),
                        percent: (width * 1000.).round() / 10.,
                        scale: (label.scale * 1000.).round() / 1000.,
                    };
                    tell(concern, Some(label.index));
                }
                // The picture that the figure copies can print it so.
                let free = |label: &&PictureLabel| {
                    let anchor = label.anchor.as_deref().and_then(find);
                    let named = authored.get(label.index).and_then(|l| l.style.as_deref());
                    let style = named.or_else(|| anchor?["style"].as_str());
                    let style = style.and_then(|id| styles.iter().find(|s| s["id"] == id));
                    let own = anchor.map(|a| &a["overlap"]).filter(|v| !v.is_null());
                    own.or(style.map(|s| &s["overlap"])).is_some_and(|v| v == "allow")
                };
                let covered: Vec<_> =
                    labels.items.iter().filter(|l| !free(l)).map(|l| (l, shapes(l), height(l))).collect();
                for (j, (label, own, tall)) in covered.iter().enumerate() {
                    let mut met = covered[..j].iter().filter(|other| meet(&other.1, own, tall.min(other.2)));
                    let Some((first, ..)) = met.next() else { continue };
                    let with = LabelNeighbour::Label { text: short(first), anchor: first.anchor.clone() };
                    let count = 1 + met.count();
                    let (text, anchor) = (short(label), label.anchor.clone());
                    tell(LabelConcern::Overlap { text, anchor, with, count }, Some(label.index));
                }
                let whole = image.destination();
                let origin = image.bounds.origin();
                let zones: Vec<_> = crate::style::array(&data["avoid"])
                    .iter()
                    .map(|z| {
                        let v = |key: &str| z[key].as_f64().unwrap_or(0.);
                        let corner = Point::new(whole.x + v("x") * whole.width, whole.y + v("y") * whole.height);
                        let at = corner - origin;
                        let area = Rect::new(at.x, at.y, v("width") * whole.width, v("height") * whole.height);
                        [quad(area, Transform::IDENTITY)]
                    })
                    .collect();
                for (label, own, tall) in &covered {
                    let mut met = zones.iter().enumerate().filter(|(_, zone)| meet(own, &zone[..], *tall));
                    let Some((first, _)) = met.next() else { continue };
                    let count = 1 + met.count();
                    let (text, anchor) = (short(label), label.anchor.clone());
                    let with = LabelNeighbour::Symbol(first + 1);
                    tell(LabelConcern::Overlap { text, anchor, with, count }, Some(label.index));
                }
                for a in anchors {
                    if let (Some(id), Some(style)) = (a["id"].as_str(), a["style"].as_str())
                        && !style.is_empty()
                        && !used.contains(id)
                    {
                        tell(LabelConcern::Unlabelled { anchor: id.into(), style: style.into() }, None);
                    }
                }
            }
        }
        out
    }
}
