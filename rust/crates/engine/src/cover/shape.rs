//! The boxes and shapes of a cover. A shape is a path of nodes in
//! fractions of its box, so it stretches with it. A gradient or a shadow
//! becomes a picture of its own, that every writer draws the same way.
use super::read::{fill, is, list, n4, num, num_or, paint, rgba, round};
use crate::{Point, Rect};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::fmt::Write;

const KAPPA: f64 = 0.5522847498307936;

/// A node and the handles of the curves that meet at it.
#[derive(Clone, Copy)]
struct Node {
    at: Point,
    into: Option<Point>,
    out: Option<Point>,
}

struct Contour {
    nodes: Vec<Node>,
    closed: bool,
}

/// Contours in fractions of a box.
pub(super) struct Path(Vec<Contour>);

fn point(value: &Value) -> Point {
    Point::new(num(&value["x"]), num(&value["y"]))
}

fn corner(at: Point) -> Node {
    Node { at, into: None, out: None }
}

/// The polygons of a traced outline.
fn polygons(outline: &Value) -> Path {
    let polygon =
        |points: &Value| Contour { nodes: list(points).iter().map(|p| corner(point(p))).collect(), closed: true };
    Path(list(outline).iter().map(polygon).collect())
}

/// The corners of a box rounded in millimetres.
fn rounded(rect: Rect, radius: f64) -> Path {
    let (w, h) = (rect.width, rect.height);
    let r = radius.min(w / 2.).min(h / 2.).max(0.);
    if r <= 0. || w <= 0. || h <= 0. {
        let nodes = [(0., 0.), (1., 0.), (1., 1.), (0., 1.)].map(|(x, y)| corner(Point::new(x, y))).into();
        return Path(vec![Contour { nodes, closed: true }]);
    }
    let (rx, ry) = (r / w, r / h);
    let (kx, ky) = (rx * KAPPA, ry * KAPPA);
    let into = |x, y, ix, iy| Node { into: Some(Point::new(ix, iy)), ..corner(Point::new(x, y)) };
    let out = |x, y, ox, oy| Node { out: Some(Point::new(ox, oy)), ..corner(Point::new(x, y)) };
    let nodes = vec![
        into(rx, 0., rx - kx, 0.),
        out(1. - rx, 0., 1. - rx + kx, 0.),
        into(1., ry, 1., ry - ky),
        out(1., 1. - ry, 1., 1. - ry + ky),
        into(1. - rx, 1., 1. - rx + kx, 1.),
        out(rx, 1., rx - kx, 1.),
        into(0., 1. - ry, 0., 1. - ry + ky),
        out(0., ry, 0., ry - ky),
    ];
    Path(vec![Contour { nodes, closed: true }])
}

impl Path {
    /// The shape of an element: its nodes, its outline or its box. A
    /// picture has none.
    pub fn of(element: &Value, rect: Rect) -> Option<Self> {
        match element["kind"].as_str()? {
            "box" => Some(rounded(rect, num(&element["radius"]))),
            "shape" if !list(&element["path"]).is_empty() => {
                let handle = |value: &Value| value.is_object().then(|| point(value));
                let node = |n: &Value| Node { at: point(n), into: handle(&n["in"]), out: handle(&n["out"]) };
                let contour = |sub: &Value| Contour {
                    nodes: list(&sub["nodes"]).iter().map(node).collect(),
                    closed: is(&sub["closed"]),
                };
                Some(Self(list(&element["path"]).iter().map(contour).collect()))
            }
            "shape" if !list(&element["outline"]).is_empty() => Some(polygons(&element["outline"])),
            _ => None,
        }
    }

    pub fn closed(&self) -> bool {
        self.0.iter().any(|contour| contour.closed)
    }

    /// The sides of a contour: a start, and each node with its handles.
    fn sides(contour: &Contour) -> impl Iterator<Item = (Node, Node)> {
        let nodes = &contour.nodes;
        // A straight side that closes is the end of the path itself.
        let last =
            nodes.last().zip(nodes.first()).filter(|(a, b)| contour.closed && (a.out.is_some() || b.into.is_some()));
        nodes.windows(2).map(|w| (w[0], w[1])).chain(last.map(|(a, b)| (*a, *b)))
    }

    /// SVG path data, with each point through `map`.
    pub fn data(&self, map: impl Fn(Point) -> Point) -> String {
        let mut out = String::new();
        let at = |p: Point| {
            let p = map(p);
            format!("{} {}", n4(p.x), n4(p.y))
        };
        for contour in self.0.iter().filter(|contour| contour.nodes.len() > 1) {
            if !out.is_empty() {
                out.push(' ');
            }
            _ = write!(out, "M {}", at(contour.nodes[0].at));
            for (a, b) in Self::sides(contour) {
                _ = if a.out.is_none() && b.into.is_none() {
                    write!(out, " L {}", at(b.at))
                } else {
                    let (first, second) = (a.out.unwrap_or(a.at), b.into.unwrap_or(b.at));
                    write!(out, " C {} {} {}", at(first), at(second), at(b.at))
                };
            }
            if contour.closed {
                out.push_str(" Z");
            }
        }
        out
    }

    /// The contours in straight steps.
    fn flat(&self, map: impl Fn(Point) -> Point) -> Vec<Vec<Point>> {
        const STEPS: u32 = 12;
        let mut out = Vec::new();
        for contour in self.0.iter().filter(|contour| contour.nodes.len() > 1) {
            let mut points = vec![contour.nodes[0].at];
            for (a, b) in Self::sides(contour) {
                if a.out.is_none() && b.into.is_none() {
                    points.push(b.at);
                    continue;
                }
                let (c, d) = (a.out.unwrap_or(a.at), b.into.unwrap_or(b.at));
                for i in 1..=STEPS {
                    let t = f64::from(i) / f64::from(STEPS);
                    let u = 1. - t;
                    let mix = |p: f64, q: f64, r: f64, s: f64| {
                        u * u * u * p + 3. * u * u * t * q + 3. * u * t * t * r + t * t * t * s
                    };
                    points.push(Point::new(mix(a.at.x, c.x, d.x, b.at.x), mix(a.at.y, c.y, d.y, b.at.y)));
                }
            }
            if points.len() > 2 {
                out.push(points.into_iter().map(&map).collect());
            }
        }
        out
    }
}

/// An outline as path data in a box of one by one.
pub(super) fn outline_data(outline: &Value) -> String {
    let mut path = polygons(outline);
    path.0.retain(|contour| contour.nodes.len() > 2);
    path.data(|p| p)
}

/// Whether flat paths cannot draw the effects of an element.
pub(super) fn needs_art(element: &Value) -> bool {
    is(&element["gradient"]) || num(&element["shadow"]["opacity"]) > 0.
}

/// A drawing in millimetres of its sheet, and the box that it covers.
pub(super) struct Art {
    pub content: String,
    pub defs: String,
    pub bounds: Rect,
}

impl Art {
    pub fn svg(&self) -> String {
        let b = self.bounds;
        let (x, y, w, h) = (n4(b.x), n4(b.y), n4(b.width), n4(b.height));
        let defs = if self.defs.is_empty() { String::new() } else { format!("<defs>{}</defs>", self.defs) };
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}mm\" height=\"{h}mm\" viewBox=\"{x} {y} {w} {h}\">{defs}{}</svg>",
            self.content
        )
    }
}

fn image(png: &[u8], r: Rect) -> String {
    let (x, y, w, h) = (n4(r.x), n4(r.y), n4(r.width), n4(r.height));
    let data = STANDARD.encode(png);
    format!(
        "<image href=\"data:image/png;base64,{data}\" preserveAspectRatio=\"none\" x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\"/>"
    )
}

/// An element with its shadow, its fill and its border. `id` is safe.
pub(super) fn art(rect: Rect, path: &Path, element: &Value, id: &str) -> Art {
    let map = |p: Point| Point::new(rect.x + p.x * rect.width, rect.y + p.y * rect.height);
    let d = path.data(map);
    let opacity = num_or(&element["opacity"], 1.);
    let closed = path.closed();
    let mut out = Art { content: String::new(), defs: String::new(), bounds: rect };
    let shadow = &element["shadow"];
    if num(&shadow["opacity"]) > 0. && closed {
        let by = point(shadow);
        let blur = num(&shadow["blur"]);
        let reach = blur * 1.5 + 0.5;
        let area = rect.translate(by).expand(reach);
        let polygons = path.flat(|p| map(p) + by);
        let png = shadow_png(&polygons, area, &shadow["color"], num(&shadow["opacity"]), blur);
        out.content += &image(&png, area);
        out.bounds = out.bounds.union(area);
    }
    let color = &element["color"];
    if is(color) && closed {
        let gradient = &element["gradient"];
        if is(gradient) {
            _ = write!(
                out.defs,
                "<clipPath id=\"{id}-clip\" clipPathUnits=\"userSpaceOnUse\"><path d=\"{d}\"/></clipPath>"
            );
            let aspect = rect.width / if rect.height == 0. { 1. } else { rect.height };
            let png = gradient_png(color, &gradient["to"], num(&gradient["angle"]), aspect, opacity);
            _ = write!(out.content, "<g clip-path=\"url(#{id}-clip)\">{}</g>", image(&png, rect));
        } else {
            let (rgb, alpha) = rgba(color);
            _ = write!(out.content, "<path d=\"{d}\" {}/>", paint("fill", rgb, alpha * opacity, n4));
        }
    }
    let width = num(&element["stroke"]["width"]);
    if width > 0. {
        let (rgb, alpha) = rgba(&element["stroke"]["color"]);
        let [r, g, b] = rgb;
        let alpha = alpha * opacity;
        let faint = if alpha < 1. { format!(" stroke-opacity=\"{}\"", n4(alpha)) } else { String::new() };
        _ = write!(
            out.content,
            "<path d=\"{d}\" fill=\"none\" stroke=\"#{r:02x}{g:02x}{b:02x}\" stroke-width=\"{}\"{faint} stroke-linejoin=\"round\"/>",
            n4(width)
        );
        out.bounds = out.bounds.union(rect.expand(width / 2.));
    }
    out
}

/// A rectangle of a colour.
pub(super) fn ground(r: Rect, color: &Value, opacity: f64) -> String {
    rect(r, &fill(color, opacity))
}

pub(super) fn rect(r: Rect, attributes: &str) -> String {
    let n = super::read::n3;
    format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" {attributes}/>",
        n(r.x),
        n(r.y),
        n(r.width),
        n(r.height)
    )
}

const SIDE: usize = 96;

/// From one colour to another along an angle, on a square of pixels.
fn gradient_png(from: &Value, to: &Value, angle: f64, aspect: f64, opacity: f64) -> Vec<u8> {
    let ((a, from), (b, to)) = (rgba(from), rgba(to));
    let (sin, cos) = angle.to_radians().sin_cos();
    // The ends are at the farthest corners of the box as it is drawn.
    let half = ((cos * aspect).abs() + sin.abs()) / 2.;
    let half = if half == 0. { 1. } else { half };
    let mut data = Vec::with_capacity(SIDE * SIDE * 4);
    let centre = |i: usize| (i as f64 + 0.5) / SIDE as f64 - 0.5;
    for y in 0..SIDE {
        for x in 0..SIDE {
            let t = (((centre(x) * aspect * cos + centre(y) * sin) / half + 1.) / 2.).clamp(0., 1.);
            let mix = |a: f64, b: f64| a + (b - a) * t;
            data.extend((0..3).map(|c| round(mix(a[c].into(), b[c].into()), 1.) as u8));
            data.push(round(255. * opacity * mix(from, to), 1.) as u8);
        }
    }
    png(SIDE, SIDE, &data)
}

const MOST: f64 = 240.;

/// The shape filled in a colour and blurred.
fn shadow_png(polygons: &[Vec<Point>], area: Rect, color: &Value, opacity: f64, blur: f64) -> Vec<u8> {
    let scale = (MOST / area.width.max(area.height).max(1e-3)).min(2.);
    let side = |length: f64| round(length * scale, 1.).clamp(1., MOST) as usize;
    let (w, h) = (side(area.width), side(area.height));
    let mut mask = vec![0_f32; w * h];
    let mut cuts = Vec::new();
    for y in 0..h {
        let line = area.y + (y as f64 + 0.5) / scale;
        cuts.clear();
        for polygon in polygons {
            for (p, q) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
                if (p.y <= line && q.y > line) || (q.y <= line && p.y > line) {
                    cuts.push(p.x + (line - p.y) / (q.y - p.y) * (q.x - p.x));
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        for pair in cuts.as_chunks::<2>().0 {
            let from = ((pair[0] - area.x) * scale - 0.5).ceil().max(0.);
            let to = ((pair[1] - area.x) * scale - 0.5).floor().min(w as f64 - 1.);
            if from <= to {
                mask[y * w + from as usize..=y * w + to as usize].fill(1.);
            }
        }
    }
    // Three box blurs come close to a Gaussian.
    let radius = round(blur * scale / 2., 1.).clamp(0., w.max(h) as f64) as usize;
    let mut other = vec![0_f32; w * h];
    if radius > 0 {
        for _ in 0..3 {
            blur_lines(&mask, &mut other, (w, 1), (h, w), radius);
            blur_lines(&other, &mut mask, (h, w), (w, 1), radius);
        }
    }
    let ([r, g, b], alpha) = rgba(color);
    let pixel = |value: &f32| [r, g, b, round(255. * f64::from(*value).min(1.) * opacity * alpha, 1.) as u8];
    png(w, h, &mask.iter().flat_map(pixel).collect::<Vec<u8>>())
}

/// Average each value with those around it along one axis. An axis is its
/// length and the distance between its values.
fn blur_lines(from: &[f32], to: &mut [f32], (len, step): (usize, usize), across: (usize, usize), radius: usize) {
    let r = radius as isize;
    for line in 0..across.0 {
        let at = |i: isize| line * across.1 + i.clamp(0, len as isize - 1) as usize * step;
        let mut sum: f64 = (-r..=r).map(|i| f64::from(from[at(i)])).sum();
        for i in 0..len as isize {
            to[at(i)] = (sum / (2 * radius + 1) as f64) as f32;
            sum += f64::from(from[at(i + r + 1)]) - f64::from(from[at(i - r)]);
        }
    }
}

/// Pixels as a PNG without compression. These pictures are small, and the
/// writers compress them.
pub(crate) fn png(width: usize, height: usize, rgba: &[u8]) -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend(kind);
        out.extend(data);
        let mut crc = !0_u32;
        for byte in &out[start..] {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 { 0xedb8_8320 ^ crc >> 1 } else { crc >> 1 };
            }
        }
        out.extend((!crc).to_be_bytes());
    }
    let mut raw = Vec::with_capacity(rgba.len() + height);
    for row in rgba.chunks_exact(width * 4) {
        raw.push(0);
        raw.extend(row);
    }
    let mut body = vec![0x78, 0x01];
    let blocks = raw.chunks(0xffff).count();
    for (i, block) in raw.chunks(0xffff).enumerate() {
        let length = block.len() as u16;
        body.push(u8::from(i + 1 == blocks));
        body.extend(length.to_le_bytes());
        body.extend((!length).to_le_bytes());
        body.extend(block);
    }
    let (mut a, mut b) = (1_u32, 0_u32);
    for byte in &raw {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    body.extend((b << 16 | a).to_be_bytes());
    let mut head = Vec::with_capacity(13);
    head.extend((width as u32).to_be_bytes());
    head.extend((height as u32).to_be_bytes());
    // Eight bits, colour with alpha.
    head.extend([8, 6, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &head);
    chunk(&mut out, b"IDAT", &body);
    chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const BOX: Rect = Rect::new(10., 20., 40., 20.);

    #[test]
    fn a_shape_stretches_with_its_box() {
        let square = Path::of(&json!({"kind": "box"}), BOX).unwrap();
        assert_eq!(square.data(|p| p), "M 0 0 L 1 0 L 1 1 L 0 1 Z");
        let round = Path::of(&json!({"kind": "box", "radius": 50}), BOX).unwrap();
        assert!(round.data(|p| p).starts_with("M 0.25 0 L 0.75 0 C 0.8881 0 1 0.2239 1 0.5 L 1 0.5"));
        let curve = json!({"kind": "shape", "path": [{"closed": false, "nodes": [
            {"x": 0, "y": 0, "out": {"x": 0.5, "y": 0}}, {"x": 1, "y": 1}]}]});
        let curve = Path::of(&curve, BOX).unwrap();
        assert_eq!((curve.data(|p| p).as_str(), curve.closed()), ("M 0 0 C 0.5 0 1 1 1 1", false));
        assert_eq!(curve.flat(|p| p)[0].len(), 13);
        assert!(Path::of(&json!({"kind": "image"}), BOX).is_none());
        assert_eq!(outline_data(&json!([[{"x": 0, "y": 0}, {"x": 1, "y": 1}]])), "");
    }

    #[test]
    fn effects_are_a_picture() {
        let element = json!({"kind": "box", "color": {"hex": "#102030"}, "gradient": {"to": {"hex": "#ffffff"}, "angle": 0},
            "shadow": {"color": {"hex": "#000000"}, "opacity": 0.5, "x": 1, "y": 1, "blur": 2},
            "stroke": {"color": {"hex": "#ff0000"}, "width": 1}});
        assert!(needs_art(&element) && !needs_art(&json!({"shadow": {"opacity": 0}})));
        let drawn = art(BOX, &Path::of(&element, BOX).unwrap(), &element, "a-x");
        assert_eq!(drawn.bounds, Rect::new(7.5, 17.5, 47., 27.));
        let svg = drawn.svg();
        assert_eq!((svg.matches("<image").count(), svg.matches("a-x-clip").count()), (2, 2));
        // The hexadecimal checksums of an empty and of a full row.
        let bytes = png(1, 1, &[1, 2, 3, 4]);
        assert_eq!(&bytes[bytes.len() - 4..], [0xae, 0x42, 0x60, 0x82]);
    }
}
