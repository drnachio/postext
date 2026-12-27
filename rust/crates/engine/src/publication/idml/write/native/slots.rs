//! What a page or a box draws round the text: running heads, titles with a
//! design, frames of boxes and the decoration of a template.
use super::{
    super::{
        fonts,
        input::{Command, Item, Line, Path, Picture, Rectangle, Rule, Run, Source, Stroke, Text},
    },
    Map as _, Scene, lines, place, source,
};
use crate::{Rect, Result, Transform, tree::value::Value, utf16::Utf16 as _};

/// The part that a drawing has on the page.
#[derive(Clone, Default)]
pub(super) struct Slot {
    pub map: Transform,
    /// Pictures stand upright on a page of vertical lines.
    pub upright: bool,
    pub role: &'static str,
    pub key: String,
    pub level: Option<u32>,
}

/// The path of a drawing.
pub(super) fn path(v: &Value, bbox: Rect) -> Path {
    let command = |c: &Value| Command {
        op: c.text("op").into(),
        x: c.num("x"),
        y: c.num("y"),
        x1: c.num("x1"),
        y1: c.num("y1"),
        x2: c.num("x2"),
        y2: c.num("y2"),
    };
    let of = |s: &Value| s.as_array().into_iter().flatten().map(command).collect();
    let pen = |s: &Value| Stroke {
        width_px: s.num("widthPx"),
        color: s.text("color").into(),
        dash: s.list("dash").iter().filter_map(Value::as_f64).collect(),
        cap: s.text("cap").into(),
        join: s.text("join").into(),
    };
    Path {
        bbox,
        fill: v["fill"].as_str().map(Into::into),
        stroke: v.get("stroke").filter(|s| s.is_object()).map(pen),
        subpaths: v.list("subpaths").iter().map(of).collect(),
        ..Default::default()
    }
}

pub(super) fn surface(rect: Rect, v: &Value) -> Rectangle {
    let width = v.num("borderWidthPx");
    let stroke = v["borderColor"].as_str().filter(|_| width > 0.);
    Rectangle {
        rect,
        fill: v["backgroundColor"].as_str().map(Into::into),
        stroke: stroke.map(Into::into),
        stroke_width_px: if stroke.is_some() { width } else { 0. },
        radius: v.num("borderRadiusPx"),
        paint: Some(v.into()),
        ..Default::default()
    }
}

/// The words of a line of a design, from its start.
fn runs(block: &Value, line: &Value, from: f64) -> Vec<Run> {
    let tracking = block.num("letterSpacingPx");
    let start = from + line.num("xOffset");
    let parts = line.list("runs");
    if parts.is_empty() {
        return vec![Run {
            text: line.text("text").into(),
            x: start,
            width: line.num("width"),
            font_string: block.text("fontString").into(),
            color: block.text("color").into(),
            text_start: Some(0),
            tracking,
            rtl: block["direction"] == "rtl",
            ..Default::default()
        }];
    }
    let order: Vec<usize> = line.list("order").iter().filter_map(|n| Some(n.as_u64()? as usize)).collect();
    let order = if order.len() == parts.len() { order } else { (0..parts.len()).collect() };
    let mut places = vec![0.; parts.len()];
    let mut x = start;
    for i in order.into_iter().filter(|i| *i < parts.len()) {
        places[i] = x;
        x += parts[i].num("width");
    }
    let mut out = vec![];
    let mut at = 0;
    for (r, x) in parts.iter().zip(places) {
        let text = source::shown(r);
        let units = text.utf16_len();
        let face = r.text("fontString");
        let word = |f: &dyn Fn(&str) -> bool| face.split_whitespace().any(f);
        let color = r["color"].as_str().or_else(|| r["chip"]["color"].as_str());
        let run = Run {
            text,
            x,
            width: r.num("width"),
            font_string: face.into(),
            color: color.unwrap_or_else(|| block.text("color")).into(),
            text_start: Some(at),
            bold: word(&|w| w == "bold" || matches!(w, "600" | "700" | "800" | "900")),
            italic: word(&|w| w == "italic"),
            small_caps: word(&|w| w == "small-caps"),
            tracking: if r.yes("rtl") { 0. } else { tracking },
            baseline_shift: -r.num("baselineShift"),
            rtl: r.yes("rtl"),
            ..Default::default()
        };
        at += units;
        if r["chip"].is_object() {
            lines::label(&mut out, run, &r["chip"], r.num("inkOffset"), |_| None);
        } else {
            out.push(run);
        }
    }
    out
}

/// The places in the source of the words of a design that repeats them.
fn places(block: &Value, lines: &mut [Line], leaders: &[(usize, usize)]) {
    let all: String = lines.iter().map(|l| l.text.as_str()).collect();
    let mut units: Vec<u16> = all.encode_utf16().collect();
    let Some(words) = block["sourceText"].as_str().filter(|_| !block["sourceMap"].is_null()) else {
        lines.iter_mut().for_each(|l| l.map = vec![-1; l.text.utf16_len()]);
        return;
    };
    for &(from, to) in leaders {
        units[from..to].fill(0);
    }
    let prefix = block["sourcePrefixLen"].as_u64().unwrap_or(0) as i64;
    let map = source::align(&units, words, &[]);
    let own = source::letters(block, 0, usize::MAX, words.utf16_len());
    let mut map = map.into_iter().map(|n| if n < prefix { -1 } else { own.get(n as usize).copied().unwrap_or(-1) });
    for l in lines {
        l.map = map.by_ref().take(l.text.utf16_len()).collect();
    }
}

impl Scene<'_> {
    fn words(&mut self, out: &mut Vec<Item>, block: &Value, slot: &Slot) {
        let area = block["bbox"].area().unwrap_or_default();
        let link = block["href"].as_str().and_then(|l| self.destination(l));
        if block["box"].is_object() {
            let mut panel = place::rect(slot.map, surface(area, &block["box"]));
            panel.link = link.clone();
            out.push(Item::Rect(panel));
        }
        let vertical = !block["vertical"].is_null();
        // Vertical lines run on their own axes, turned about the top right
        // corner of their box.
        let (map, bbox, from) = if vertical {
            let axes = Transform([0., 1., -1., 0., area.right(), area.y]);
            (axes.then(slot.map), Rect::new(0., 0., area.height, area.width), 0.)
        } else {
            (slot.map, area, area.x)
        };
        let height = fonts::parse(block.text("fontString")).3 * 1.2;
        let mut leaders = vec![];
        let mut at = 0;
        let mut lines = vec![];
        for line in block.list("lines") {
            let mut runs = runs(block, line, from);
            for run in &mut runs {
                run.page_link = None;
                match &link {
                    Some(super::Target::Page(page)) => run.page_link = Some(*page),
                    Some(super::Target::Url(url)) => run.href = Some(url.clone()),
                    None => (),
                }
            }
            let mut own = at;
            for r in line.list("runs") {
                let units = source::shown(r).utf16_len();
                if r.yes("leader") {
                    leaders.push((own, own + units));
                }
                own += units;
            }
            let text: String = runs.iter().map(|r| r.text.as_str()).collect();
            at += text.utf16_len();
            lines.push(Line {
                x: from + line.num("xOffset"),
                width: line.num("width"),
                baseline: line.num("baselineY"),
                line_height: height,
                align: if line["wordSpacingPx"].is_null() { "left" } else { "justify" }.into(),
                rtl: block["direction"] == "rtl",
                vertical: vertical || slot.upright,
                text,
                runs,
                ..Default::default()
            });
        }
        if lines.is_empty() {
            return;
        }
        places(block, &mut lines, &leaders);
        self.mark(&mut lines);
        let text = Text {
            bbox,
            role: slot.role.into(),
            level: slot.level,
            source: Some(Source { block_key: Some(slot.key.clone()) }),
            clip: block.yes("clip").then_some(bbox),
            lines,
            ..Default::default()
        };
        out.push(Item::Text(place::text(map, text)));
    }

    fn artwork(&mut self, out: &mut Vec<Item>, block: &Value, slot: &Slot) -> Result<()> {
        let area = block["bbox"].area().unwrap_or_default();
        let whole = Picture {
            image_kind: block["imageKind"].as_str().unwrap_or("bitmap").into(),
            file_id: block.text("fileId").into(),
            alt: block.text("altText").into(),
            alt_is_label: block.yes("altIsLabel"),
            link: block["href"].as_str().and_then(|l| self.destination(l)),
            ..Default::default()
        };
        // Each piece of a picture that frames a box brings its own part.
        let pieces: Vec<_> = match block["slices"].as_array() {
            Some(list) => list.iter().filter_map(|p| Some((p["dst"].area()?, p["src"].area()))).collect(),
            None => vec![(area, block["crop"].area())],
        };
        for (rect, crop) in pieces {
            let mut picture = Picture { rect, crop, ..whole.clone() };
            self.asset(&mut picture, None)?;
            out.push(Item::Image(if slot.upright {
                Picture { rect: slot.map.bounds(rect), ..picture }
            } else {
                place::picture(slot.map, picture)
            }));
        }
        Ok(())
    }

    /// What a slot draws, in its order.
    pub fn slot<'v>(
        &mut self,
        out: &mut Vec<Item>,
        blocks: impl IntoIterator<Item = &'v Value>,
        slot: &Slot,
    ) -> Result<()> {
        for block in blocks {
            let area = block["bbox"].area().unwrap_or_default();
            let link = block["href"].as_str().and_then(|l| self.destination(l));
            match block.text("kind") {
                "text" => self.words(out, block, slot),
                "rule" => {
                    let t = block.num("thicknessPx");
                    let (x1, y1, x2, y2) = if block["direction"] == "vertical" {
                        (area.x + t / 2., area.y, area.x + t / 2., area.bottom())
                    } else {
                        (area.x, area.y + t / 2., area.right(), area.y + t / 2.)
                    };
                    let color = block.text("color").into();
                    let rule = Rule { link, x1, y1, x2, y2, color, width_px: t, ..Default::default() };
                    out.push(Item::Rule(place::rule(slot.map, rule)));
                }
                "box" => {
                    let panel = Rectangle { link, ..surface(area, &block["box"]) };
                    out.push(Item::Rect(place::rect(slot.map, panel)));
                }
                "image" => self.artwork(out, block, slot)?,
                "path" => out.push(Item::Path(place::path(slot.map, Path { link, ..path(block, area) }))),
                "pathGroup" => {
                    for item in block.list("items") {
                        let own = Path { link: link.clone(), ..path(item, area) };
                        out.push(Item::Path(place::path(slot.map, own)));
                    }
                }
                _ => (),
            }
        }
        Ok(())
    }
}
