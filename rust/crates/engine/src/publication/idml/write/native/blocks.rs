//! The blocks of the text: their markers, initials and lines, the designs of
//! their titles and boxes, and the figures among them.
use super::{
    super::{
        fonts,
        input::{Command, Item, Line, Path, Rectangle, Rule, Run, Source, Stroke, Text},
    },
    Map as _, Scene, marks, place,
    slots::{Slot, surface},
    source,
};
use crate::{Rect, Result, Transform, tree::value::Value, utf16::Utf16 as _};

/// Where a block is set.
#[derive(Clone, Default)]
pub(super) struct Site {
    pub map: Transform,
    /// Its lines run down the page.
    pub vertical: bool,
    /// The page reads from right to left.
    pub mirrored: bool,
    /// The column that shows it.
    pub clip: Option<Rect>,
}

/// The name that the parts of a block share where a break cut it.
pub(super) fn key(block: &Value) -> String {
    if let Some(note) = block["footnoteNote"].as_str() {
        return format!("fn{note}");
    }
    block["contentIndex"].as_u64().map_or_else(|| block.text("id").to_owned(), |n| format!("b{n}"))
}

fn role(block: &Value) -> &'static str {
    if !block["footnoteNote"].is_null() {
        return "footnote";
    }
    match block.text("type") {
        "heading" => "heading",
        "listItem" => "list",
        "blockquote" => "quote",
        "code" => "code",
        "callout" => "callout",
        _ => "body",
    }
}

/// A row of runs from a start of its own, such as a marker or an initial.
fn row(runs: Vec<Run>, map: Vec<i64>, baseline: f64, size: f64, height: f64) -> Text {
    let left = runs.iter().map(|r| r.x).fold(f64::INFINITY, f64::min);
    let right = runs.iter().map(|r| r.x + r.width).fold(f64::NEG_INFINITY, f64::max);
    let line = Line {
        text: runs.iter().map(|r| r.text.as_str()).collect(),
        x: left,
        width: right - left,
        baseline,
        line_height: height,
        align: "left".into(),
        runs,
        map,
        ..Default::default()
    };
    Text { bbox: Rect::new(left, baseline - size, right - left, size * 1.2), lines: vec![line], ..Default::default() }
}

/// The box of a task, with its tick.
fn task(v: &Value, x: f64, y: f64, color: &str, map: Transform) -> Vec<Item> {
    let (side, pen) = (v.num("side"), v.num("stroke"));
    let y = y - side / 2.;
    let frame = Rectangle {
        rect: Rect::new(x + pen / 2., y + pen / 2., side - pen, side - pen),
        stroke: Some(color.into()),
        stroke_width_px: pen,
        ..Default::default()
    };
    let mut out = vec![Item::Rect(place::rect(map, frame))];
    if v.yes("checked") {
        let points = [("M", 0.22, 0.52), ("L", 0.42, 0.72), ("L", 0.78, 0.28)];
        let tick =
            points.map(|(op, u, v)| Command { op: op.into(), x: x + u * side, y: y + v * side, ..Default::default() });
        let stroke =
            Stroke { color: color.into(), width_px: pen, cap: "round".into(), join: "round".into(), dash: vec![] };
        let bbox = Rect::new(x, y, side, side);
        let tick = Path { bbox, subpaths: vec![tick.to_vec()], stroke: Some(stroke), ..Default::default() };
        out.push(Item::Path(place::path(map, tick)));
    }
    out
}

impl Scene<'_> {
    fn marker(&mut self, out: &mut Vec<Item>, block: &Value, site: &Site) {
        let Some(x) = block["bulletOffsetX"].as_f64() else { return };
        let first = &block["lines"][0];
        let color = block["bulletColor"].as_str().unwrap_or_else(|| block.text("color"));
        let middle = block["bulletY"].as_f64().or(first["baseline"].as_f64());
        if block["bulletBox"].is_object() {
            let y = middle.unwrap_or_else(|| block["bbox"].num("y"));
            out.extend(task(&block["bulletBox"], x, y, color, site.map));
            return;
        }
        let glyph = &block["bulletChip"]["runs"][0];
        let own = if block["bulletText"].is_null() && glyph.is_object() {
            (glyph["text"].as_str(), glyph["fontString"].as_str())
        } else {
            (block["bulletText"].as_str(), block["bulletFontString"].as_str())
        };
        let (Some(text), Some(font), Some(middle)) = (own.0.filter(|t| !t.is_empty()), own.1, middle) else { return };
        let size = fonts::parse(font).3;
        let base = block["bulletBaselineY"].as_f64();
        let baseline = base.unwrap_or(middle + size * 0.3);
        let apart = block["separatorFontString"].as_str().unwrap_or(font);
        // A separator in a face of its own is centred on the marker.
        let raised = if base.is_some() { 0. } else { baseline - (middle + fonts::parse(apart).3 * 0.3) };
        let ink = block["separatorColor"].as_str().unwrap_or(color);
        let separator = block["separatorText"].as_str().filter(|t| !t.is_empty()).zip(block["separatorX"].as_f64());
        let prefix = block["prefixText"].as_str().filter(|t| !t.is_empty()).zip(block["prefixX"].as_f64());
        let mut parts = vec![(text, x, font, color, 0.)];
        if let Some((text, x)) = separator {
            if let Some((before, at)) = prefix {
                parts.insert(0, (before, at, apart, ink, raised));
            }
            parts.push((text, x, apart, ink, raised));
        }
        let mut at = 0;
        let run = |(text, x, font, color, shift): (&str, f64, &str, &str, f64)| {
            let start = at;
            at += text.utf16_len();
            Run {
                text: text.into(),
                x,
                width: fonts::parse(font).3 * 0.55 * text.utf16_len() as f64,
                font_string: font.into(),
                color: color.into(),
                text_start: Some(start),
                baseline_shift: shift,
                rtl: !block["bulletDirection"].is_null(),
                ..Default::default()
            }
        };
        let runs: Vec<_> = parts.into_iter().map(run).collect();
        let mut text = row(runs, vec![-1; at], baseline, size, first["bbox"].num("height"));
        self.mark(&mut text.lines);
        text.role = "marker".into();
        text.source = Some(Source { block_key: Some(key(block)) });
        text.clip = site.clip;
        out.push(Item::Text(place::text(site.map, text)));
    }

    fn initial(&mut self, out: &mut Vec<Item>, block: &Value, site: &Site) {
        let Some(cap) = block.get("dropCap").filter(|c| c.is_object()) else { return };
        let mut runs: Vec<Run> = vec![];
        for part in [&cap["hang"], cap].into_iter().filter(|p| p.is_object()) {
            runs.push(Run {
                text: part.text("text").into(),
                x: part.num("x"),
                width: part.num("width"),
                font_string: part.text("fontString").into(),
                color: cap.text("color").into(),
                text_start: Some(runs.iter().map(|r| r.text.utf16_len()).sum()),
                ..Default::default()
            });
        }
        let count = runs.iter().map(|r| r.text.utf16_len()).sum();
        let map = source::letters(block, cap.num("plainStart") as usize, cap.num("plainEnd") as usize, count);
        let size = cap.num("fontSizePx");
        let mut text = row(runs, map, cap.num("baselineY"), size, size);
        self.mark(&mut text.lines);
        text.role = "dropCap".into();
        text.source = Some(Source { block_key: Some(key(block)) });
        text.clip = site.clip;
        out.push(Item::Text(place::text(site.map, text)));
    }

    fn lines(&mut self, out: &mut Vec<Item>, block: &Value, site: &Site) {
        let ink = block.text("color");
        let mut over = vec![];
        let mut lines = vec![];
        for line in block.list("lines") {
            out.extend(marks::bands(line, site.map));
            let (placed, rules) = self.body_line(line, block, site.vertical, site.mirrored);
            lines.push(placed);
            // A rule between two words follows the size and the ink of the block.
            let size = fonts::parse(block.text("fontString")).3;
            for r in rules {
                let y = line.num("baseline") + size * 0.1;
                let rule = Rule { y1: y, y2: y, width_px: (size * 0.05).max(0.5), color: ink.into(), ..r };
                over.push(Item::Rule(place::rule(site.map, rule)));
            }
            over.extend(marks::lines(line, ink, site.map));
            over.extend(marks::beside(line, ink, site.map));
        }
        if block.yes("strikethroughText") {
            let pen = (block["lines"][0]["bbox"].num("height") * 0.05).max(1.);
            for line in block.list("lines") {
                let r = line["bbox"].area().unwrap_or_default();
                let y = line.num("baseline") - r.height * 0.28;
                let (x1, x2, color) = (r.x, r.right(), ink.into());
                let rule = Rule { x1, x2, y1: y, y2: y, color, width_px: pen, ..Default::default() };
                over.push(Item::Rule(place::rule(site.map, rule)));
            }
        }
        if !lines.is_empty() {
            self.mark(&mut lines);
            let text = Text {
                bbox: block["bbox"].area().unwrap_or_default(),
                role: role(block).into(),
                level: block["headingLevel"].as_u64().map(|n| n as u32),
                paragraph_style: block["paragraphStyleId"].as_str().map(Into::into),
                source: Some(Source { block_key: Some(key(block)) }),
                clip: site.clip,
                lines,
                ..Default::default()
            };
            out.push(Item::Text(place::text(site.map, text)));
        }
        out.extend(over);
    }

    /// The words of a comic strip. Its drawing stands on the sheet.
    pub fn strip(&mut self, out: &mut Vec<Item>, block: &Value, site: &Site) {
        let caption = &block["stripCaption"];
        if !caption.is_object() || block.yes("hidden") {
            return;
        }
        self.enter(block);
        if let Some(area) = caption["bar"]["rect"].area() {
            let at = &block["bbox"];
            let rect = area.translate(crate::Point::new(at.num("x"), at.num("y")));
            let fill = caption["bar"]["background"].as_str().map(Into::into);
            out.push(Item::Rect(place::rect(site.map, Rectangle { rect, fill, ..Default::default() })));
        }
        let (first, count) = (caption.num("firstLine") as usize, caption.num("lineCount") as usize);
        let own = block.list("lines").iter().skip(first).take(count);
        let mut area: Option<Rect> = None;
        let mut lines = vec![];
        for line in own.clone() {
            out.extend(marks::bands(line, site.map));
            let mut placed = self.body_line(line, block, site.vertical, site.mirrored).0;
            placed.map.fill(-1);
            lines.push(placed);
            let r = line["bbox"].area().unwrap_or_default();
            area = Some(area.map_or(r, |a| a.union(r)));
        }
        let Some(bbox) = area else { return };
        self.mark(&mut lines);
        let source = Some(Source { block_key: Some(format!("{}:caption", key(block))) });
        let text = Text { bbox, role: "caption".into(), source, clip: site.clip, lines, ..Default::default() };
        out.push(Item::Text(place::text(site.map, text)));
        out.extend(own.flat_map(|line| marks::lines(line, block.text("color"), site.map)));
    }

    /// What a block shows, on the sheet.
    pub fn block(&mut self, out: &mut Vec<Item>, block: &Value, site: &Site) -> Result<()> {
        if block.yes("hidden") {
            return Ok(());
        }
        self.cancel.check()?;
        self.enter(block);
        let mut site = site.clone();
        if let Some(turn) = block.get("turn").filter(|t| t.is_object()) {
            // Printed upside down.
            let about = Transform([-1., 0., 0., -1., 2. * turn.num("cx"), 2. * turn.num("cy")]);
            site.map = about.then(site.map);
            site.clip = None;
        }
        if block["designOverlay"].is_object() {
            let slot = Slot {
                map: site.map,
                upright: site.vertical,
                role: match block.text("type") {
                    "callout" => "callout",
                    "heading" => "heading",
                    _ => "design",
                },
                key: key(block),
                level: block["headingLevel"].as_u64().map(|n| n as u32),
            };
            return self.slot(out, block["designOverlay"].list("blocks"), &slot);
        }
        if block["resourceBlock"].is_object() {
            return self.resource(out, block, &site);
        }
        self.marker(out, block, &site);
        self.initial(out, block, &site);
        self.lines(out, block, &site);
        Ok(())
    }

    /// The plate under the words of a label.
    pub fn plate(out: &mut Vec<Item>, v: &Value, map: Transform) {
        let Some(area) = v["rect"].area() else { return };
        let mut own = surface(area, v);
        own.fill = v["color"].as_str().map(Into::into);
        own.stroke = v["border"]["color"].as_str().map(Into::into);
        own.stroke_width_px = v["border"].num("widthPx");
        own.radius = v.num("radiusPx");
        own.paint = None;
        out.push(Item::Rect(place::rect(map, own)));
    }
}
