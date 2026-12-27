//! Words set on a picture. They belong to the figure that places the
//! picture, and their points to the resource.
use super::{BoxPaint, PlacedLine};
use crate::{Alignment, BlockId, Color, ParagraphStyle, Point, Rect, Transform, markup::Text, paint::Shape};
use std::sync::Arc;

/// The labels of one placed picture.
#[derive(Clone, Debug, PartialEq)]
pub struct PictureLabels {
    /// The figure that writes them, which can stand before the picture.
    pub owner: BlockId,
    /// Those that are drawn, in the order of the figure.
    pub items: Arc<[PictureLabel]>,
    /// Those that name no point of the picture.
    pub undrawn: Arc<[UndrawnLabel]>,
    /// Description of the picture, when it has to name the words that are
    /// not drawn.
    pub alternative: Option<Arc<str>>,
}

/// A label whose anchor the picture does not have, or any label of a video.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndrawnLabel {
    /// Its number among the labels of the figure, from zero.
    pub index: usize,
    /// The name it gives.
    pub anchor: Option<Arc<str>>,
    /// Its words, on one line.
    pub text: Arc<str>,
}

/// `Description (one, other)`, with the marks of the script of the words.
pub(crate) fn describe(alt: &str, undrawn: &[UndrawnLabel]) -> String {
    let words: Vec<_> = undrawn.iter().map(|l| &*l.text).filter(|s| !s.is_empty()).collect();
    let any = |test: fn(char) -> bool| words.iter().any(|s| s.chars().any(test));
    let (open, comma, close) =
        if any(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}')) {
            ("\u{ff08}", "\u{3001}", "\u{ff09}")
        } else if any(|c| matches!(c, '\u{600}'..='\u{6ff}')) {
            (" (", "\u{60c} ", ")")
        } else {
            (" (", ", ", ")")
        };
    match (alt.is_empty(), words.is_empty()) {
        (_, true) => alt.to_owned(),
        (true, _) => words.join(comma),
        _ => format!("{alt}{open}{}{close}", words.join(comma)),
    }
}

/// One label as it is drawn. Distances are in layout pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct PictureLabel {
    /// Its number among the labels of the figure, from zero.
    pub index: usize,
    /// Words with their references resolved. The source offsets count from
    /// the start of the figure.
    pub text: Arc<Text>,
    /// Point of the resource it names, unless it gives its own.
    pub anchor: Option<Arc<str>>,
    /// Label style in effect.
    pub style: Option<Arc<str>>,
    /// The point its box stands at, from the top left of the visible picture.
    pub at: Point,
    /// Clockwise turn about that point, in degrees.
    pub turn: f64,
    /// Lines on the axes of the label, whose origin is that point.
    pub lines: Arc<[PlacedLine]>,
    /// Box of the lines on the same axes.
    pub bounds: Rect,
    /// What the words stand on, on the same axes.
    pub plate: Option<(Rect, BoxPaint)>,
    /// Colour and width of the outline round the letters.
    pub halo: Option<(Color, f64)>,
    /// Line that joins it to its point, from the top left of the picture.
    pub leader: Arc<[Shape]>,
    /// Part of the authored size it is set at.
    pub scale: f64,
    /// Its words do not fit its width at the least size of its style.
    pub overflow: bool,
    /// The key of a map, with one entry in each line.
    pub legend: bool,
    /// The side at which its lines are even.
    pub align: Alignment,
    /// The look of its words at that size.
    pub(crate) face: Arc<ParagraphStyle>,
    /// How its leader was asked for.
    pub(crate) line: Option<Arc<LeaderLine>>,
}

/// The settings of a leader. Distances are in layout pixels.
#[derive(Debug, PartialEq)]
pub(crate) struct LeaderLine {
    /// The point it goes to, from the top left of the visible picture.
    pub to: Point,
    pub elbow: bool,
    pub color: Color,
    pub width: f64,
    pub dash: Vec<f64>,
    /// Size of the marks at its ends.
    pub size: f64,
    pub caps: [Option<&'static str>; 2],
    pub opacity: f64,
    /// Room between the label and the line.
    pub gap: f64,
}

impl PictureLabel {
    /// From the axes of the label to those of the picture, whose visible
    /// part has its top left corner at `origin`.
    pub fn placement(&self, origin: Point) -> Transform {
        let to = Transform::translation(origin + self.at);
        if self.turn == 0. { to } else { Transform::rotation(self.turn.to_radians(), Point::ZERO).then(to) }
    }

    /// Whether its words are set in columns.
    pub(crate) fn vertical(&self) -> bool {
        self.lines.first().is_some_and(|l| l.line.writing.vertical())
    }

    /// Its plate, or the box of its lines.
    pub fn extent(&self) -> Rect {
        self.plate.as_ref().map_or(self.bounds, |p| p.0)
    }

    /// What it paints on its own axes, without its leader.
    pub fn own_paint_bounds(&self) -> Rect {
        let halo = self.halo.map_or(0., |h| h.1);
        self.lines.iter().map(|l| l.paint_bounds().expand(halo)).fold(self.extent(), Rect::union)
    }

    /// Everything it paints, for a picture with its corner at `origin`.
    pub fn paint_bounds(&self, origin: Point) -> Rect {
        let own = self.placement(origin).bounds(self.own_paint_bounds());
        if self.leader.is_empty() { own } else { own.union(crate::paint::area(&self.leader).translate(origin)) }
    }

    /// The lines that say something, each with its words as they are read:
    /// a symbol as its description in brackets.
    pub(crate) fn rows(&self) -> impl Iterator<Item = (&PlacedLine, String)> {
        let read = |l: &PlacedLine| {
            let mut out = String::new();
            if l.line.runs.iter().all(|r| r.chip.is_none()) {
                out.push_str(l.text());
            } else {
                // The runs stand as they are painted, which is not the order
                // of the words in a line from right to left.
                let mut runs: Vec<_> = l.line.runs.iter().filter(|r| !r.is_leader()).collect();
                runs.sort_by_key(|r| r.text.start);
                for run in runs {
                    match run.chip.as_deref() {
                        Some(chip) => match (chip.alt.as_deref(), &chip.label) {
                            (Some(alt), _) if !alt.is_empty() => out.extend(["[", alt, "]"]),
                            (_, Some(label)) => out.push_str(label.text()),
                            _ => (),
                        },
                        None => out.push_str(l.line.run_text(run).unwrap_or_default()),
                    }
                }
            }
            out.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        self.lines.iter().map(move |l| (l, read(l))).filter(|(_, s)| !s.is_empty())
    }

    /// Its words as they are read. The entries of a legend are set apart.
    pub fn reading(&self) -> String {
        let rows: Vec<_> = self.rows().map(|r| r.1).collect();
        rows.join(if self.legend { "; " } else { " " })
    }
}

impl PictureLabels {
    /// Everything they paint, for a picture with its corner at `origin`.
    pub fn paint_bounds(&self, origin: Point) -> Option<Rect> {
        self.items.iter().map(|l| l.paint_bounds(origin)).reduce(Rect::union)
    }
}
