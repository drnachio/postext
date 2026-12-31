//! Tables: matrices, arrays, alignments and numbered displays.
use super::*;
use strokes::{Dash, frame, segment};

const LINE: f64 = 0.07;

struct Grid {
    /// Height and depth of each row, width of each column.
    rows: Vec<[f64; 2]>,
    columns: Vec<f64>,
    label: f64,
}
/// One value for each place, the last one repeated.
fn spread<T: Copy>(list: Vec<T>, n: usize, usual: T) -> Vec<T> {
    let last = list.last().copied().unwrap_or(usual);
    list.into_iter().chain(std::iter::repeat(last)).take(n).collect()
}
struct Settings<'a> {
    n: &'a Node,
    wide: Vec<Option<f64>>,
    gaps: [Vec<f64>; 2],
    rules: [Vec<&'a str>; 2],
    frame: Option<&'a str>,
    edge: f64,
    inside: [f64; 2],
    even: bool,
}
impl Settings<'_> {
    /// Space on both sides of every column or row.
    fn halves(&self, i: usize) -> Vec<f64> {
        let inner = self.gaps[i].iter().map(|v| v / 2.);
        std::iter::once(self.inside[i]).chain(inner).chain([self.inside[i]]).collect()
    }
    fn lines(&self, i: usize) -> Vec<f64> {
        self.rules[i].iter().map(|s| if *s == "none" { 0. } else { LINE }).collect()
    }
    fn between(&self, i: usize) -> f64 {
        self.lines(i).iter().sum::<f64>() + self.gaps[i].iter().sum::<f64>()
    }
}
impl Node {
    fn on(&self, key: &str) -> bool {
        self.attribute(key).is_some_and(|v| v != "false" && !v.is_empty())
    }
    fn words(&self, key: &str) -> Vec<&str> {
        self.attribute(key).unwrap_or("").split_whitespace().collect()
    }
}

impl Style<'_> {
    fn settings<'a>(self, n: &'a Node, rows: usize, cols: usize) -> Settings<'a> {
        // An empty frame has its space and no line.
        let frame = n.attribute("frame").filter(|v| *v != "none");
        let lengths = |key, usual: &str, count| {
            let list: Vec<f64> = n.words(key).iter().map(|v| self.length(v, 1.)).collect();
            spread(list, count, self.length(usual, 0.))
        };
        let inside = if frame.is_some() { lengths("framespacing", "0.4em", 2) } else { vec![0.; 2] };
        let inside = if frame.is_some() && n.words("framespacing").len() < 2 {
            [inside[0], n.words("framespacing").first().map_or(self.length("0.5ex", 0.), |_| inside[0])]
        } else {
            [inside[0], inside[1]]
        };
        Settings {
            n,
            wide: vec![None; cols],
            gaps: [
                lengths("columnspacing", ".8em", cols.saturating_sub(1)),
                lengths("rowspacing", "1ex", rows.saturating_sub(1)),
            ],
            rules: [
                spread(n.words("columnlines"), cols.saturating_sub(1), "none"),
                spread(n.words("rowlines"), rows.saturating_sub(1), "none"),
            ],
            frame,
            edge: if frame.is_some_and(|v| !v.is_empty()) { LINE } else { 0. },
            inside,
            even: n.on("equalrows"),
        }
    }
    /// Cells of a row, then its label. Signs alone in a cell grow to the
    /// other cells of the row, or to those of the column.
    fn cells(self, n: &Node, rows: usize, cols: usize) -> Result<Vec<Vec<Boxed>>> {
        let reach = |c: &Node, vertical| c.children.len() == 1 && stretch::reach(c, vertical).is_some();
        let grows = |c: &Node, vertical| reach(c, vertical) || c.children.len() > 1 && lone(c, vertical);
        let mut out: Vec<Vec<Option<Boxed>>> = vec![];
        for row in &n.children {
            let count = row.children.len() + usize::from(row.label.is_some());
            let signs = row.children.iter().filter(|c| grows(c, true)).count();
            let all = signs > 1 && signs == count;
            let wait = |c: &Node| count > 1 && grows(c, true) || rows > 1 && !grows(c, true) && grows(c, false);
            let style = self.of_row(row);
            let mut line = vec![];
            let mut size = [0_f64; 2];
            for c in &row.children {
                let b = if !wait(c) || all { Some(style.child(c)?) } else { None };
                if let Some(b) = b.as_ref().filter(|_| all || !grows(c, true)) {
                    size = [size[0].max(b.h), size[1].max(b.d)]
                }
                line.push(b.filter(|_| !wait(c)))
            }
            for (c, slot) in row.children.iter().zip(&mut line) {
                if count > 1 && grows(c, true) {
                    let grow = Stretch { vertical: true, size, pair: true, settled: all };
                    *slot = Some(style.layout(c, Some(grow))?)
                }
            }
            out.push(line)
        }
        for i in 0..if rows > 1 { cols } else { 0 } {
            let cell = |j: usize| n.children[j].children.get(i);
            let sign = |j: usize| cell(j).is_some_and(|c| !grows(c, true) && grows(c, false));
            let signs = (0..rows).filter(|j| sign(*j)).count();
            if signs == 0 {
                continue;
            }
            let all = signs > 1 && signs == rows;
            let mut w = 0_f64;
            for (j, line) in out.iter().enumerate() {
                if all {
                    w = w.max(cell(j).map_or(Ok(0.), |c| self.of_row(&n.children[j]).child(c).map(|b| b.w))?)
                } else if let Some(Some(b)) = line.get(i) {
                    w = w.max(b.w)
                }
            }
            for (j, line) in out.iter_mut().enumerate() {
                if let Some(c) = cell(j).filter(|_| sign(j)) {
                    let grow = Stretch { vertical: false, size: [w, 0.], pair: false, settled: all };
                    line[i] = Some(self.of_row(&n.children[j]).layout(c, Some(grow))?)
                }
            }
        }
        Ok(out.into_iter().map(|l| l.into_iter().map(|b| b.unwrap_or_default()).collect()).collect())
    }
    /// A row may be set smaller than its table.
    fn of_row(self, row: &Node) -> Self {
        Self { scale: self.size(row.tex.level), ..self }
    }
    fn shape(self, n: &Node, cells: &[Vec<Boxed>], labels: &[Option<Boxed>], cols: usize) -> Grid {
        let mut out = Grid { rows: vec![], columns: vec![0.; cols], label: 0. };
        for ((row, line), label) in n.children.iter().zip(cells).zip(labels) {
            let (mut h, mut d, mut most) = (0_f64, 0_f64, 0_f64);
            let ratio = self.of_row(row).scale / self.scale;
            let mut add = |b: &Boxed, align: u8| {
                let mut size = [b.h * ratio, b.d * ratio];
                if !n.tex.is(Tex::RAGGED) {
                    size = [size[0].max(0.75), size[1].max(0.25)]
                }
                if align == 0 {
                    h = h.max(size[0]);
                    d = d.max(size[1])
                } else {
                    most = most.max(size[0] + size[1])
                }
            };
            for ((c, b), w) in row.children.iter().zip(line).zip(&mut out.columns) {
                add(b, c.tex.align[1]);
                *w = w.max(b.w * ratio)
            }
            if let (Some(b), Some(c)) = (label, &row.label) {
                add(b, c.tex.align[1]);
                out.label = out.label.max(b.w * ratio)
            }
            let more = (most - (h + d)) / 2.;
            if more >= 0.00001 {
                h += more;
                d += more
            }
            out.rows.push([h, d])
        }
        out
    }
    /// Widths the attributes give, for a table with or without its own.
    fn widths(self, set: &Settings, shape: &Grid, whole: Option<f64>) -> Vec<Option<f64>> {
        let (n, cols) = (set.n, shape.columns.len());
        let free = whole.map(|w| w - set.between(0) - 2. * set.inside[0]);
        if n.on("equalcolumns") {
            let widest = shape.columns.iter().copied().fold(0., f64::max);
            return vec![Some(free.map_or(widest, |w| (w.max(0.)) / cols.max(1) as f64)); cols];
        }
        let kinds = spread(n.words("columnwidth"), cols, "auto");
        let Some(free) = free else {
            let fixed = |x: &&str| (!matches!(*x, "auto" | "fit") && !x.ends_with('%')).then(|| self.length(x, 0.));
            return kinds.iter().map(fixed).collect();
        };
        let fits = |kind| kinds.iter().filter(|k| **k == kind).count();
        let (fit, auto) = (fits("fit"), fits("auto"));
        let own = |i: usize| match kinds[i] {
            "fit" | "auto" => shape.columns[i],
            x => self.length(x, free),
        };
        let left = free - (0..cols).map(own).sum::<f64>();
        let share = if left > 0. { left / fit.max(if fit > 0 { 1 } else { auto }).max(1) as f64 } else { 0. };
        let takes = |i: usize| kinds[i] == "fit" || kinds[i] == "auto" && fit == 0;
        (0..cols).map(|i| Some(own(i) + if takes(i) { share } else { 0. })).collect()
    }
    pub(super) fn table(self, n: &Node) -> Result<Boxed> {
        let rows = n.children.len();
        let cols = n.children.iter().map(|r| r.children.len()).max().unwrap_or(0);
        let mut set = self.settings(n, rows, cols);
        let inside = Self { measure: 0., ..self };
        let cells = inside.cells(n, rows, cols)?;
        let mut labels = vec![];
        for row in &n.children {
            labels.push(row.label.as_deref().map(|l| self.of_row(row).child(l)).transpose()?)
        }
        let mut shape = self.shape(n, &cells, &labels, cols);
        let tagged = labels.iter().any(Option::is_some);
        let room = shape.label + n.attribute("minlabelspacing").map_or(0.8, |v| self.length(v, 1.));
        let within = n.on("data-width-includes-label");
        let mut side = [0.; 2];
        if tagged {
            let room = if within { room - set.inside[0] } else { room };
            side = if within { [0., room] } else { [room; 2] }
        }
        let asked = n.attribute("width").filter(|v| *v != "auto");
        let share = asked.is_some_and(|v| v.ends_with('%'));
        set.wide = self.widths(&set, &shape, asked.filter(|_| !share).map(|v| self.length(v, 0.)));
        let total = |set: &Settings, shape: &Grid| {
            let all = set.wide.iter().zip(&shape.columns).map(|(a, b)| a.unwrap_or(*b));
            // One sum from left to right. A proof tree rounds this width.
            all.chain(set.lines(0)).chain(set.gaps[0].iter().copied()).sum::<f64>() + 2. * (set.edge + set.inside[0])
        };
        let mut w = total(&set, &shape);
        if let Some(v) = asked {
            w = w.max(self.length(v, 0.) + 2. * set.edge);
            if share {
                // Use local em for a table under a size command. Intrinsically
                // wide contents still overflow and must be reported.
                let available = if self.scale > 0. { self.measure / self.scale } else { 0. };
                let whole = (side[0] + w + side[1]).max(available);
                let whole = w.max(self.length(v, whole)) - if within { side[0] + side[1] } else { 0. };
                set.wide = self.widths(&set, &shape, Some(whole));
                w = total(&set, &shape)
            }
        }
        for (slot, v) in shape.columns.iter_mut().zip(&set.wide) {
            *slot = v.unwrap_or(*slot)
        }
        let highest = shape.rows.iter().map(|[h, d]| h + d).fold(0., f64::max);
        if set.even {
            for row in &mut shape.rows {
                let [h, d] = *row;
                *row = [(highest + h - d) / 2., (highest - h + d) / 2.]
            }
        }
        let of = |i: usize| shape.rows.iter().map(move |r| r[i]);
        let all = of(0).chain(of(1)).chain(set.lines(1)).chain(set.gaps[1].iter().copied());
        let height = all.sum::<f64>() + 2. * (set.edge + set.inside[1]);
        let (h, d) = place(&set, &shape, height);
        let mut out = Boxed { w, h, d, l: 0., ..Boxed::empty() };
        self.fill_table(&mut out, &set, &shape, cells, labels);
        (out.l, out.r) = (side[0], side[1]);
        Ok(out)
    }
    fn fill_table(
        self,
        out: &mut Boxed,
        set: &Settings,
        shape: &Grid,
        cells: Vec<Vec<Boxed>>,
        labels: Vec<Option<Boxed>>,
    ) {
        let (across, down) = (set.halves(0), set.halves(1));
        let edges = |i: usize| {
            let inner = set.lines(i);
            std::iter::once(set.edge).chain(inner).chain([set.edge]).collect::<Vec<_>>()
        };
        let (upright, level) = (edges(0), edges(1));
        // Added in the order of the reference, which rounds each place.
        let mut top = out.h - set.edge;
        let mut marks = Boxed::empty();
        for (j, ((row, line), label)) in set.n.children.iter().zip(cells).zip(labels).enumerate() {
            let [h, d] = shape.rows[j];
            let y = top - down[j] - h;
            let ground = |n: &Node| n.attribute("mathbackground").and_then(color::read).map(MathFill::Rgb);
            if let Some(fill) = ground(row) {
                let low = d + down[j + 1] + level[j + 1] / 2.;
                let tall = level[j] / 2. + down[j] + h + low;
                out.rule(0., y - low, out.w, tall, fill)
            }
            // Places in a row are in the size of the row.
            let ratio = self.of_row(row).scale / self.scale;
            let mut line_box = Boxed { ratio, ..Boxed::empty() };
            let [own_h, own_d] = [h / ratio, d / ratio];
            let (mut x, mut inner) = (set.edge, set.edge);
            for (i, (c, b)) in row.children.iter().zip(line).enumerate() {
                let w = shape.columns[i];
                if let Some(fill) = ground(c) {
                    let wide = across[i] + w + across[i + 1] + (upright[i] + upright[i + 1]) / 2.;
                    let low = d + down[j + 1];
                    let q = [x - upright[i] / 2., -low, wide, h + low + down[j]].map(|v| v / ratio);
                    line_box.rule(q[0], q[1], q[2], q[3], fill)
                }
                let at = inner + across[i] / ratio + aside(c, &b, w / ratio);
                inner += (across[i] + w + across[i + 1] + upright[i + 1]) / ratio;
                let up = raise(c, &b, [own_h, own_d]);
                line_box.draw(b, at, up);
                x += across[i] + w + across[i + 1] + upright[i + 1]
            }
            out.draw(line_box, 0., y);
            if let (Some(mut b), Some(c)) = (label, &row.label) {
                b.ratio = ratio;
                let up = raise(c, &b, [own_h, own_d]) * ratio;
                out.labels.push((y + up, b))
            }
            top -= down[j] + h + d + down[j + 1] + level[j + 1]
        }
        let fill = self.fill;
        let mut rule = |[a, b, c, d]: [f64; 4], style: &str| {
            let at = |x, y| Point::new(pos(x), pos(y));
            let path = segment(at(a, b), at(c, d), LINE * 1000., Dash::named(style));
            marks.mark(Shape::Path(path.into()), fill)
        };
        let short = |style: &str| if style == "dotted" { LINE / 2. } else { 0. };
        let mut x = set.edge;
        for (i, style) in set.rules[0].iter().copied().enumerate() {
            x += across[i] + shape.columns[i] + across[i + 1];
            if style != "none" {
                let mid = x + LINE / 2.;
                rule([mid, short(style) - out.d, mid, out.h - short(style)], style)
            }
            x += upright[i + 1]
        }
        let mut y = out.h - set.edge;
        for (j, style) in set.rules[1].iter().copied().enumerate() {
            y -= down[j] + shape.rows[j][0] + shape.rows[j][1] + down[j + 1];
            if style != "none" {
                let mid = y - LINE / 2.;
                rule([short(style), mid, out.w - short(style), mid], style)
            }
            y -= level[j + 1]
        }
        if let Some(style) = set.frame.filter(|v| !v.is_empty()) {
            let q = [LINE / 2., LINE / 2. - out.d, out.w - LINE, out.h + out.d - LINE].map(pos);
            let path = frame(q, LINE * 1000., Dash::named(style));
            marks.mark(Shape::Path(path.into()), fill)
        }
        out.ink.extend(marks.ink)
    }
}
/// A cell of several elements with one sign to grow, and spaces.
fn lone(c: &Node, vertical: bool) -> bool {
    c.tex.core != 0 && stretch::reach(c, vertical).is_some()
}
fn aside(c: &Node, b: &Boxed, w: f64) -> f64 {
    match c.tex.align[0] {
        1 => 0.,
        2 => w - b.w,
        _ => (w - b.w) / 2.,
    }
}
fn raise(c: &Node, b: &Boxed, [h, d]: [f64; 2]) -> f64 {
    let (own, low) = (b.h.max(0.75), b.d.max(0.25));
    match c.tex.align[1] {
        1 => h - own,
        2 => low - d,
        3 => ((h - own) - (d - low)) / 2.,
        _ => 0.,
    }
}
/// Height and depth from the row or the place the table is aligned by.
fn place(set: &Settings, shape: &Grid, height: f64) -> (f64, f64) {
    let mut words = set.n.attribute("align").unwrap_or("axis").split_whitespace();
    let name = words.next().unwrap_or("axis");
    let count = shape.rows.len() as i64;
    let row = words.next().and_then(|w| w.parse::<i64>().ok()).map(|i| if i < 0 { i + count + 1 } else { i });
    let Some(row) = row.filter(|i| (1..=count).contains(i)) else {
        let half = height / 2.;
        return match name {
            "top" => (0., height),
            "bottom" => (height, 0.),
            "axis" => (half + 0.25, half - 0.25),
            _ => (half, half),
        };
    };
    let i = row as usize - 1;
    let (space, lines) = (set.halves(1), set.lines(1));
    let mut y = set.edge;
    for j in 0..i {
        y += space[j] + (shape.rows[j][0] + shape.rows[j][1]) + space[j + 1] + lines[j]
    }
    let [h, d] = shape.rows[i];
    y += match name {
        "center" => space[i] + (h + d) / 2.,
        "bottom" => space[i] + h + d + space[i + 1],
        "baseline" => space[i] + h,
        "axis" => space[i] + h - 0.25,
        _ => 0.,
    };
    (y, height - y)
}

// A tagged display is a pair of nested viewports. The body is
// centered while the number keeps its right edge at the measure.
pub(super) fn tagged(mut b: Boxed, em: f64, measure: Option<f64>) -> Result<MathLayout> {
    let numbers = std::mem::take(&mut b.labels);
    let width = width_px(b.w, em, measure).max(measure.unwrap_or(0.));
    let height = ex(b.h + b.d, em);
    // As in unnumbered math, the public box retains the reported
    // total height when it is recovered from ascent and depth.
    let ascent = height - ex(b.d, em);
    let h = pos(b.h);
    let units = pos(b.h + b.d);
    let scale = (height / units).min(width);
    let device = fixed(em / 1000., 1e6) * fixed(1000. / em, 100.);
    let y = (height - units * scale) / 2. + h * scale;
    let body_x = (width - scale) / 2. - (pos(b.w / 2. - b.aside) + pos(b.aside)) * scale;
    let place = |boxx: &mut Boxed, x: f64, dy: f64| {
        boxx.scale_ink(scale * device, scale * device);
        for item in &mut boxx.ink {
            item.origin.x += x * device;
            item.origin.y += (dy * scale - y) * device;
        }
    };
    place(&mut b, body_x, 0.);
    for (dy, mut number) in numbers {
        number.flatten();
        let label_x = width - scale - pos(number.w) * scale;
        place(&mut number, label_x, pos(dy));
        b.ink.extend(number.ink);
    }
    Ok(MathLayout {
        width,
        ascent,
        depth: height - ascent,
        scale: 1.,
        view_box: Rect::new(0., 0., width, height),
        ink: b.ink.into(),
    })
}
