use super::super::{
    input::{Line, Text},
    runs::Row,
    style::{Format, Props, Tab},
};
use super::{Entry, Writer};
use crate::style::pixels;
use crate::utf16::Utf16 as _;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Edges {
    pub left: f64,
    pub right: f64,
}
impl Edges {
    pub fn start(self, l: &Line) -> f64 {
        l.x - self.left
    }
    pub fn room(self, l: &Line) -> f64 {
        self.right - l.x - l.width
    }
    pub fn from<'a>(items: &'a [Entry<'_>]) -> HashMap<&'a str, Self> {
        let mut edges = HashMap::<&str, Self>::new();
        for entry in items {
            let t = &entry.text;
            if t.lines.is_empty() {
                continue;
            }
            let e = edges.entry(entry.frame.as_str()).or_insert(Self { left: t.bbox.x, right: t.bbox.right() });
            e.left = e.left.min(t.bbox.x);
            e.right = e.right.max(t.bbox.right());
        }
        edges
    }
    pub fn indent(self, lines: &[Line], base: Option<f64>, rtl: bool, k: f64) -> Format {
        let start = |l: &Line| if rtl { self.room(l) } else { self.start(l) };
        let end = |l: &Line| if rtl { self.start(l) } else { self.room(l) };
        let mut iter = lines.iter().filter(|l| rtl || !l.rtl);
        let Some(head) = iter.next() else { return Format::default() };
        let mut min = f64::INFINITY;
        let mut room = end(head);
        for l in iter {
            min = min.min(start(l));
            room = room.min(end(l))
        }
        let primary = if min.is_finite() { min } else { base.unwrap_or_else(|| start(head)) }.max(0.);
        let first = start(head) - primary;
        let pt = |px: f64| if px.abs() < 0.01 { 0. } else { px * k };
        Format {
            left: pt(if rtl { room.max(0.) } else { primary }),
            first: pt(if rtl { first } else { first.max(-primary) }),
            right: pt(if rtl { primary } else { room.max(0.) }),
            ..Default::default()
        }
    }
}

pub(super) fn dominant(rows: &[Row]) -> Option<(&Props, usize)> {
    let mut scores = Vec::<(&Props, usize)>::new();
    let mut chars = 0;
    let mut best = None;
    let mut max = 0;
    for p in rows.iter().flat_map(|r| &r.pieces) {
        let len = p.text.trim().utf16_len();
        chars += len;
        let (props, n) = if let Some((props, n)) = scores.iter_mut().find(|(b, _)| p.props.same(b)) {
            *n += len;
            (*props, *n)
        } else {
            scores.push((&p.props, len));
            (&p.props, len)
        };
        if best.is_none() || n > max {
            best = Some(props);
            max = n
        }
    }
    best.map(|p| (p, chars))
}

pub(super) fn alignment(lines: &[Line], kept: bool) -> Option<&'static str> {
    if lines.iter().any(|l| l.align == "justify") {
        if kept && lines.last().is_some_and(|l| l.align == "justify") {
            return Some("FullyJustified");
        }
        if kept && lines.iter().any(|l| l.rtl) {
            return Some("RightJustified");
        }
        return Some("LeftJustified");
    }
    let first = lines.first()?.align.as_str();
    if !kept && first == "left" && lines.iter().all(|l| l.last) {
        return None;
    }
    Some(match first {
        "right" => "RightAlign",
        "center" => "CenterAlign",
        _ => "LeftAlign",
    })
}

impl Writer<'_> {
    pub(super) fn style_name(&self, entry: &Entry<'_>) -> String {
        let t = &entry.text;
        let default = match t.role.as_str() {
            "body" => "Body",
            "heading" => "Heading",
            "list" => "List",
            "quote" => "Quote",
            "caption" => "Caption",
            "footnote" => "Footnote",
            "header" => "Header",
            "footer" => "Footer",
            "design" => "Design",
            role => role,
        };
        let name = self.options.style_names.get(&t.role).map_or(default, String::as_str);
        let mut result = if t.role == "heading" {
            format!("{name} {}", t.level.unwrap_or(1))
        } else if let Some(s) = &entry.style {
            s.clone()
        } else if t.role == "body" {
            t.paragraph_style.as_ref().or(entry.callout.as_ref()).cloned().unwrap_or_else(|| name.into())
        } else if t.role == "callout" && entry.callout.is_some() {
            format!("{} title", entry.callout.as_deref().unwrap_or_default())
        } else {
            name.to_owned()
        };
        if self.halo.is_some() {
            result.push_str(" (halo)")
        }
        result
    }
    pub(super) fn paragraph_design(&self, t: &Text) -> Option<&crate::ParagraphStyle> {
        if t.role != "body" {
            return None;
        }
        Some(t.paragraph_style.as_ref().and_then(|k| self.design.named.get(k.as_str())).unwrap_or(&self.design.body))
    }
    pub(super) fn tabs(&self, t: &Text, width: f64, scale: f64) -> Vec<Tab> {
        let Some(design) = self.paragraph_design(t) else { return Vec::new() };
        let body = &self.config["bodyText"];
        let own = t
            .paragraph_style
            .as_deref()
            .and_then(|name| self.config["paragraphStyles"].as_array()?.iter().find(|p| p["id"] == name));
        let setting = |key: &str| own.and_then(|v| v.get(key)).unwrap_or(&body[key]);
        let px = |v: &serde_json::Value| pixels(v, design.dpi, design.text.size).unwrap_or_default();
        let measure = (width / scale - design.inset - design.end_inset.unwrap_or(0.)).max(0.);
        let position = |p: f64| (design.inset + p) * scale * self.k;
        let mut out = Vec::new();
        let mut last: f64 = 0.;
        for tab in setting("tabStops").as_array().into_iter().flatten() {
            let at = &tab["at"];
            let n = if at == "end" {
                measure
            } else if let Some(p) = at["percent"].as_f64() {
                p / 100. * measure
            } else {
                px(at)
            };
            last = last.max(n);
            let mut def = Tab::left(position(n));
            def.alignment = match tab["align"].as_str() {
                Some("end") => "RightAlign",
                Some("center") => "CenterAlign",
                Some("decimal") => "CharacterAlign",
                _ => "LeftAlign",
            };
            if def.alignment == "CharacterAlign" {
                def.character = tab["decimalChar"].as_str().unwrap_or(".").into()
            }
            def.leader = match tab["leader"].as_str().unwrap_or_default() {
                "rule" => "_",
                s => s,
            }
            .into();
            out.push(def);
        }
        let step = px(setting("tabInterval"));
        if step > 0. {
            let mut n = ((last / step).floor() + 1.) * step;
            while n <= measure + 0.01 && out.len() < 64 {
                out.push(Tab::left(position(n)));
                n += step;
            }
        }
        out.sort_by(|a, b| a.position.total_cmp(&b.position));
        out
    }
}
