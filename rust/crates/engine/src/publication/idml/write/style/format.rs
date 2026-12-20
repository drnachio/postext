use super::super::{
    colors::Colors,
    fonts::Face,
    input::Run,
    markup::{Attr, N, attr},
};
use std::{fmt::Write, sync::Arc};

pub(in super::super) fn round(n: f64) -> f64 {
    let low = n.floor();
    if n - low >= 0.5 { low + 1. } else { low }
}
pub(super) fn hundredths(n: f64) -> i64 {
    round(n * 100.) as i64
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(in super::super) struct Props {
    pub font: Arc<str>,
    pub style: Arc<str>,
    pub size: f64,
    pub color: Arc<str>,
    pub tracking: f64,
    pub caps: bool,
    pub position: Option<&'static str>,
    pub shift: Option<f64>,
    pub underline: bool,
    pub strike: bool,
    pub stroke: Option<(Arc<str>, f64)>,
    pub overprint: bool,
}
impl Props {
    pub fn from_run(colors: &mut Colors, face: Face, run: &Run, k: f64) -> Self {
        let paint = colors.paint(&run.color);
        let size = face.size * k;
        Self {
            font: face.family,
            style: face.style,
            size,
            overprint: paint.as_ref().is_some_and(|p| p.overprint),
            color: paint.map_or_else(|| Arc::from("Color/Black"), |p| p.id),
            tracking: round(run.tracking / face.size * 10_000.) / 10.,
            caps: run.small_caps,
            position: match run.script.as_deref() {
                Some("sup") => Some("Superscript"),
                Some("sub") => Some("Subscript"),
                _ => None,
            },
            shift: (run.baseline_shift != 0.).then_some(run.baseline_shift * k),
            underline: run.underline,
            strike: run.strike,
            stroke: None,
        }
    }
    pub fn same(&self, p: &Self) -> bool {
        self.font == p.font
            && self.style == p.style
            && (self.size - p.size).abs() < 0.01
            && self.color == p.color
            && self.tracking == p.tracking
            && self.caps == p.caps
            && self.position == p.position
            && self.shift == p.shift
            && self.underline == p.underline
            && self.strike == p.strike
            && self.stroke == p.stroke
            && self.overprint == p.overprint
    }
    pub fn face(&self) -> String {
        format!("{} {} {} pt", self.font, self.style, hundredths(self.size) as f64 / 100.)
    }
    pub fn attrs(&self, out: &mut String, style: Option<&Self>) {
        if style.is_none_or(|s| s.font != self.font || s.style != self.style) {
            attr(out, "FontStyle", Attr(&self.style))
        }
        if style.is_none_or(|s| (s.size - self.size).abs() >= 0.01) {
            attr(out, "PointSize", N(self.size))
        }
        if style.is_none_or(|s| s.color != self.color) {
            attr(out, "FillColor", Attr(&self.color))
        }
        if style.is_none_or(|s| s.tracking != self.tracking) {
            attr(out, "Tracking", N(self.tracking))
        }
        if self.caps && style.is_none_or(|s| !s.caps) {
            attr(out, "Capitalization", "SmallCaps")
        }
        if let Some(position) = self.position
            && style.is_none_or(|s| s.position != self.position)
        {
            attr(out, "Position", position)
        }
        if let Some(shift) = self.shift
            && style.is_none_or(|s| s.shift != self.shift)
        {
            attr(out, "BaselineShift", N(shift))
        }
        if self.underline != style.is_some_and(|s| s.underline) {
            attr(out, "Underline", self.underline)
        }
        if self.strike != style.is_some_and(|s| s.strike) {
            attr(out, "StrikeThru", self.strike)
        }
        if let Some((color, weight)) = &self.stroke
            && style.is_none_or(|s| s.stroke != self.stroke)
        {
            attr(out, "StrokeColor", Attr(color));
            attr(out, "StrokeWeight", N(*weight));
            attr(out, "EndJoin", "RoundEndJoin");
        }
        if self.overprint != style.is_some_and(|s| s.overprint) {
            attr(out, "OverprintFill", self.overprint)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Tab {
    pub position: f64,
    pub alignment: &'static str,
    pub character: String,
    pub leader: String,
}
impl Tab {
    pub fn left(position: f64) -> Self {
        Self { position, alignment: "LeftAlign", character: ".".into(), leader: String::new() }
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(in super::super) struct Format {
    pub left: f64,
    pub first: f64,
    pub right: f64,
    pub after: f64,
    pub tabs: Vec<Tab>,
}
impl Format {
    pub fn attrs(&self, out: &mut String, style: Option<&Self>) {
        for (i, key) in ["LeftIndent", "FirstLineIndent", "RightIndent", "SpaceAfter"].iter().enumerate() {
            let v = self.values()[i];
            if style.map_or(v.abs() >= 0.005, |base| (v - base.values()[i]).abs() >= 0.01) {
                attr(out, key, N(v))
            }
        }
    }
    pub fn tabs(&self) -> String {
        let mut out = String::from(r#"<TabList type="list">"#);
        for t in &self.tabs {
            write!(out,r#"<ListItem type="record"><Alignment type="enumeration">{}</Alignment><AlignmentCharacter type="string">{}</AlignmentCharacter><Leader type="string">{}</Leader><Position type="unit">{}</Position></ListItem>"#,t.alignment,Attr(&t.character),Attr(&t.leader),N(t.position)).expect("String writer");
        }
        out.push_str("</TabList>");
        out
    }
    pub fn values(&self) -> [f64; 4] {
        [self.left, self.first, self.right, self.after]
    }
}
