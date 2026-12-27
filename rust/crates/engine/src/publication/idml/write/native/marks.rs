//! The bands and the lines that go with the marks of a line, and the codes
//! that stand beside it.
use super::super::input::{Command, Item, Path, Rectangle, Rule, Stroke};
use super::{Map as _, place};
use crate::{Point, Rect, Transform, tree::value::Value};

fn op(op: &str, x: f64, y: f64) -> Command {
    Command { op: op.into(), x, y, ..Default::default() }
}
fn curve(a: Point, b: Point, to: Point) -> Command {
    Command { op: "C".into(), x1: a.x, y1: a.y, x2: b.x, y2: b.y, x: to.x, y: to.y }
}

fn hull(points: &[Point]) -> Rect {
    points.iter().map(|p| Rect::new(p.x, p.y, 0., 0.)).reduce(Rect::union).unwrap_or_default()
}

pub(super) fn ellipse(r: Rect) -> Vec<Command> {
    let (rx, ry, c) = (r.width / 2., r.height / 2., r.center());
    let (kx, ky) = (rx * 0.5522847498, ry * 0.5522847498);
    let p = |x: f64, y: f64| Point::new(c.x + x, c.y + y);
    vec![
        op("M", c.x + rx, c.y),
        curve(p(rx, ky), p(kx, ry), p(0., ry)),
        curve(p(-kx, ry), p(-rx, ky), p(-rx, 0.)),
        curve(p(-rx, -ky), p(-kx, -ry), p(0., -ry)),
        curve(p(kx, -ry), p(rx, -ky), p(rx, 0.)),
        op("Z", 0., 0.),
    ]
}

/// A colour as it prints over white paper. The document has no transparent
/// text marks.
fn over_paper(color: &str, opacity: f64) -> String {
    let Some(c) = crate::Color::from_hex(color).filter(|_| opacity < 1. && color.len() == 7) else {
        return color.into();
    };
    let a = opacity.max(0.);
    let mix = |v: u8| (f64::from(v) * a + 255. * (1. - a)).round() as u8;
    crate::Color::rgb(mix(c.r), mix(c.g), mix(c.b)).hex()
}

/// The numbers that a rough edge is drawn with, the same on every page.
fn random(seed: u32) -> impl FnMut() -> f64 {
    let mut a = seed.max(1);
    move || {
        a = a.wrapping_add(0x6d2b_79f5);
        let mut t = (a ^ (a >> 15)).wrapping_mul(a | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.
    }
}

/// A band with uneven edges.
fn rough(area: Rect, rough: f64, seed: u32) -> Vec<Command> {
    let Rect { x, y, width: w, height: h } = area;
    let rough = rough.clamp(0., 1.);
    let mut next = random(seed);
    let wobble = h * 0.1 * rough;
    let drift = (next() - 0.5) * h * 0.16 * rough;
    let slant = h * 0.3 * rough;
    let n = (w / (h * 0.6).max(2.)).ceil().max(2.) as usize;
    let (mut top, mut foot) = (vec![], vec![]);
    for i in 0..=n {
        let t = i as f64 / n as f64;
        let along = drift * (t - 0.5);
        top.push(Point::new(x + w * t, y + along + (next() - 0.5) * 2. * wobble));
        foot.push(Point::new(x + w * t, y + h + along + (next() - 0.5) * 2. * wobble));
    }
    top[0].x += slant;
    foot[n].x -= slant * 0.5;
    top[n].x += slant * 0.25;
    foot.reverse();
    let mut out = vec![op("M", top[0].x, top[0].y)];
    for (side, points) in [&top, &foot].into_iter().enumerate() {
        if side == 1 {
            out.push(op("L", points[0].x, points[0].y));
        }
        for (i, p) in points.iter().enumerate().skip(1) {
            out.push(match points.get(i + 1) {
                Some(q) => Command {
                    op: "Q".into(),
                    x1: p.x,
                    y1: p.y,
                    x: (p.x + q.x) / 2.,
                    y: (p.y + q.y) / 2.,
                    ..Default::default()
                },
                None => op("L", p.x, p.y),
            });
        }
    }
    out.push(op("Z", 0., 0.));
    out
}

/// The bands under the words of a line.
pub(super) fn bands(line: &Value, map: Transform) -> Vec<Item> {
    let start = line["bbox"].num("x");
    let band = |h: &Value| {
        let area = Rect::new(start + h.num("x"), line.num("baseline") + h.num("y"), h.num("width"), h.num("height"));
        let fill = Some(over_paper(h.text("color"), h["opacity"].as_f64().unwrap_or(1.)));
        if h.num("rough") > 0. {
            if area.width <= 0. || area.height <= 0. {
                return None;
            }
            let outline = rough(area, h.num("rough"), h["seed"].as_f64().unwrap_or(1.) as u32);
            let points: Vec<_> = outline.iter().filter(|c| c.op != "Z").map(|c| Point::new(c.x, c.y)).collect();
            let path = Path { bbox: hull(&points), fill, subpaths: vec![outline], ..Default::default() };
            return Some(Item::Path(place::path(map, path)));
        }
        let radius = h.num("radiusLeft").max(h.num("radiusRight"));
        Some(Item::Rect(place::rect(map, Rectangle { rect: area, fill, radius, ..Default::default() })))
    };
    line.list("highlights").iter().filter_map(band).collect()
}

/// The lines of the marks of a line, over its words.
pub(super) fn lines(line: &Value, ink: &str, map: Transform) -> Vec<Item> {
    let mut out = vec![];
    for m in line.list("marks").iter().filter(|m| m.yes("markLine")) {
        let ink = m["color"].as_str().unwrap_or(ink);
        let (x, y) = (line["bbox"].num("x") + m.num("x"), line.num("baseline") + m.num("y"));
        let (length, pen) = (m.num("length"), m.num("thickness"));
        if length <= 0. {
            continue;
        }
        let rule = |by: f64, from: f64, to: f64| {
            let r = Rule {
                x1: from,
                y1: y + by,
                x2: to,
                y2: y + by,
                color: ink.into(),
                width_px: pen,
                ..Default::default()
            };
            Item::Rule(place::rule(map, r))
        };
        let path = |p: Path| Item::Path(place::path(map, p));
        match m.text("kind") {
            "double" => {
                let half = m["gap"].as_f64().unwrap_or(pen * 2.) / 2.;
                out.extend([rule(-half, x, x + length), rule(half, x, x + length)]);
            }
            "dashed" => {
                let dash = m["size"].as_f64().unwrap_or(3.).max(0.1);
                let gap = m["gap"].as_f64().unwrap_or(2.).max(0.);
                if length <= dash {
                    out.push(rule(0., x, x + length));
                    continue;
                }
                let count = ((length - dash) / (dash + gap)).round().max(1.);
                let pitch = (length - dash) / count;
                out.extend((0..=count as usize).map(|i| x + i as f64 * pitch).map(|x| rule(0., x, x + dash)));
            }
            "dotted" => {
                let size = m.num("size");
                let r = size / 2.;
                let span = (length - size).max(0.);
                let gap = m.num("gap");
                let count = if gap > 0. { (span / gap).round() } else { 0. };
                let at = |i: usize| if count > 0. { span * i as f64 / count } else { span / 2. };
                let dot = |i: usize| ellipse(Rect::new(x + at(i), y - r, size, size));
                let bbox = Rect::new(x, y - r, length, size);
                let subpaths = (0..=count as usize).map(dot).collect();
                out.push(path(Path { bbox, fill: Some(ink.into()), subpaths, ..Default::default() }));
            }
            "wavy" => {
                let wave = m["wavelength"].as_f64().unwrap_or(4.);
                let half = m["amplitude"].as_f64().unwrap_or(1.) / 2.;
                let steps = ((length / wave) * 12.).ceil().max(2.);
                let at = |i: usize| {
                    let s = length * i as f64 / steps;
                    Point::new(x + s, y + half * (std::f64::consts::TAU * s / wave).sin())
                };
                let points: Vec<_> = (0..=steps as usize).map(at).collect();
                let line = points.iter().enumerate().map(|(i, p)| op(if i == 0 { "M" } else { "L" }, p.x, p.y));
                let stroke = Stroke {
                    width_px: pen,
                    color: ink.into(),
                    cap: "round".into(),
                    join: "round".into(),
                    ..Default::default()
                };
                let subpaths = vec![line.collect()];
                out.push(path(Path { bbox: hull(&points), stroke: Some(stroke), subpaths, ..Default::default() }));
            }
            _ => out.push(rule(0., x, x + length)),
        }
    }
    out
}

/// The dark squares of a code as one path over `area`, with its margin.
pub(super) fn code(qr: &Value, area: Rect, color: &str) -> Option<Item> {
    let (m, quiet) = (qr.num("moduleSize"), qr.num("quietZone"));
    let rows = qr.list("rows");
    let side = m * (rows.len() as f64 + 2. * quiet);
    let k = if side > 0. { area.width / side } else { 1. };
    let mut subpaths = vec![];
    for (n, row) in rows.iter().enumerate() {
        let mut at = 0;
        for run in row.as_str().unwrap_or_default().as_bytes().chunk_by(|a, b| a == b) {
            if run[0] == b'1' {
                let x = area.x + (quiet + at as f64) * m * k;
                let y = area.y + (quiet + n as f64) * m * k;
                let (right, foot) = (x + run.len() as f64 * m * k, y + m * k);
                subpaths.push(vec![
                    op("M", x, y),
                    op("L", right, y),
                    op("L", right, foot),
                    op("L", x, foot),
                    op("Z", 0., 0.),
                ]);
            }
            at += run.len();
        }
    }
    (!subpaths.is_empty())
        .then(|| Item::Path(Path { bbox: area, fill: Some(color.into()), subpaths, ..Default::default() }))
}

/// The code that leads to the link of a note, at the start of its line.
pub(super) fn beside(line: &Value, ink: &str, map: Transform) -> Option<Item> {
    let qr = line.get("qr").filter(|q| q.is_object())?;
    let (at, side) = (&line["bbox"], qr.num("side"));
    let area = map.bounds(Rect::new(at.num("x") + qr.num("dx"), at.num("y") + qr.num("dy"), side, side));
    code(qr, area, qr["color"].as_str().unwrap_or(ink))
}

/// What is drawn over a video: its mark and its code. They never read
/// backwards.
pub(super) fn video(v: &Value, body: Rect, map: Transform) -> Vec<Item> {
    let [a, b, c, d, ..] = map.0;
    let map =
        if a * d - b * c < 0. { Transform([-1., 0., 0., 1., 2. * body.x + body.width, 0.]).then(map) } else { map };
    let mut out = vec![];
    let within = |v: &Value| v["rect"].area().map(|r| r.translate(body.origin()));
    if let Some((mark, r)) = v.get("playMark").and_then(|m| Some((m, within(m)?))) {
        let plain = mark["shape"] == "triangle";
        let s = r.height * if plain { 0.9 } else { 0.42 };
        let w = s * 0.866;
        let x = r.x + r.width / 2. + w * if plain { 0.05 } else { 0.12 };
        let y = r.y + r.height / 2.;
        let tri = vec![
            op("M", x - w / 2., y - s / 2.),
            op("L", x + w / 2., y),
            op("L", x - w / 2., y + s / 2.),
            op("Z", 0., 0.),
        ];
        let mut ground = mark.text("background").to_owned();
        let alpha = mark["backgroundOpacity"].as_f64().unwrap_or(1.);
        if alpha < 1. && ground.len() == 7 {
            ground += &format!("{:02x}", (alpha.max(0.) * 255.).round() as u8);
        }
        let mut sign =
            Path { bbox: r, fill: Some(mark.text("color").into()), subpaths: vec![tri], ..Default::default() };
        if plain {
            sign.stroke =
                Some(Stroke { width_px: r.height * 0.08, color: ground, join: "round".into(), ..Default::default() });
        } else if mark["shape"] == "circle" {
            let disc = Path { bbox: r, fill: Some(ground), subpaths: vec![ellipse(r)], ..Default::default() };
            out.push(Item::Path(place::path(map, disc)));
        } else {
            let plate = Rectangle { rect: r, fill: Some(ground), radius: r.height * 0.24, ..Default::default() };
            out.push(Item::Rect(place::rect(map, plate)));
        }
        out.push(Item::Path(place::path(map, sign)));
    }
    if let Some((qr, r)) = v.get("qr").and_then(|q| Some((q, within(q)?))) {
        let fill = Some(qr.text("background").into());
        out.push(Item::Rect(place::rect(
            map,
            Rectangle { rect: r, fill, radius: qr.num("radius"), ..Default::default() },
        )));
        if let Some(Item::Path(p)) = code(qr, r, qr.text("color")) {
            out.push(Item::Path(place::path(map, p)));
        }
    }
    out
}
