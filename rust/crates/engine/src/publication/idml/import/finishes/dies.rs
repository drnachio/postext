use super::shapes::{Hole, bounds, mirror, outline};
use super::*;
use crate::paint::{PathElement::*, parse_path_data};
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Label {
    pub id: String,
    pub d: String,
    pub view_box: Option<[f64; 2]>,
    name: String,
    wrap: Option<Value>,
}
impl Label {
    pub fn read(item: &Item) -> Option<Self> {
        let raw = label_pairs(item.props.properties.get("Label").into_iter())?;
        let label = serde_json::from_str::<Value>(raw.get("postext:die")?).ok()?;
        let string = |key: &str| label[key].as_str().unwrap_or("").to_owned();
        let view_box = match label["viewBox"].as_array().map(Vec::as_slice) {
            Some([w, h]) if w.as_f64()? > 0. && h.as_f64()? > 0. => Some([w.as_f64()?, h.as_f64()?]),
            _ => None,
        };
        let gap = &label["wrap"]["gap"];
        let wrap = if label["wrap"] == false {
            Some(json!(false))
        } else if gap["value"].is_number() && gap["unit"].is_string() {
            Some(json!({"gap":{"value":gap["value"],"unit":gap["unit"]}}))
        } else {
            None
        };
        Some(Self { id: string("id"), name: string("name"), d: string("d"), view_box, wrap })
    }
    fn fit(&self, path: &Path) -> Option<(Point, f64, f64)> {
        if self.d.is_empty() {
            return None;
        }
        let [w, h] = self.view_box.unwrap_or([1., 1.]);
        let flat = parse_path_data(&self.d).ok().unwrap_or_default();
        let mut anchors = flat
            .iter()
            .filter_map(|cmd| match *cmd {
                Move(p) | Line(p) | Cubic(_, _, p) | Quad(_, p) => Some(p),
                Close => None,
            })
            .collect::<Vec<_>>();
        if anchors.is_empty() {
            anchors = vec![Point::default(), Point::new(w, 0.), Point::new(w, h), Point::new(0., h)]
        }
        let unit = Grid::distinct(anchors.iter().copied());
        let u = Bounds::of(unit)?;
        let b = bounds(path)?;
        if u.width() <= 0. || u.height() <= 0. {
            return None;
        }
        let sx = b.width() / u.width();
        let sy = b.height() / u.height();
        let p = Point::new(b.left - u.left * sx, b.top - u.top * sy);
        let mapped = Grid::distinct(anchors.iter().map(|a| Point::new(p.x + a.x * sx, p.y + a.y * sy)));
        if mapped.len() != path.points.len() {
            return None;
        }
        let mut grid = Grid::new(0.5);
        for p in &path.points {
            grid.insert(p.anchor)
        }
        mapped.iter().all(|&q| grid.near(q, true)).then_some((p, w * sx, h * sy))
    }
}
// Keep anchor comparisons local, even on a detailed custom silhouette.
struct Grid {
    epsilon: f64,
    cells: HashMap<(i64, i64), Vec<Point>>,
}
impl Grid {
    fn new(epsilon: f64) -> Self {
        Self { epsilon, cells: HashMap::new() }
    }
    fn cell(&self, p: Point) -> (i64, i64) {
        ((p.x / self.epsilon).floor() as i64, (p.y / self.epsilon).floor() as i64)
    }
    fn insert(&mut self, p: Point) {
        self.cells.entry(self.cell(p)).or_default().push(p)
    }
    fn near(&self, p: Point, inclusive: bool) -> bool {
        let (x, y) = self.cell(p);
        for a in x.saturating_sub(1)..=x.saturating_add(1) {
            for b in y.saturating_sub(1)..=y.saturating_add(1) {
                if let Some(points) = self.cells.get(&(a, b))
                    && points.iter().any(|q| {
                        let d = (p.x - q.x).abs().max((p.y - q.y).abs());
                        d < self.epsilon || (inclusive && d == self.epsilon)
                    })
                {
                    return true;
                }
            }
        }
        false
    }
    fn distinct(points: impl Iterator<Item = Point>) -> Vec<Point> {
        let mut grid = Self::new(0.001);
        let mut out = Vec::new();
        for p in points {
            if !grid.near(p, false) {
                grid.insert(p);
                out.push(p)
            }
        }
        out
    }
}
struct Leaf {
    path: Path,
    shape: Hole,
    label: Option<Arc<Label>>,
    leaves: BTreeSet<usize>,
}
impl Leaf {
    fn place(&self, first: usize, count: usize, pages: &[&Page]) -> (Value, usize) {
        let s = &self.shape;
        let mut page = 2 * first + 1;
        let mut v = json!({"shape":s.kind});
        let mut origin = Point::new(s.b.left, s.b.top);
        let (mut width, mut height) = (s.b.width(), s.b.height());
        if let Some(l) = self.label.as_deref() {
            if !l.name.is_empty() {
                v["name"] = json!(l.name)
            }
            if let Some(w) = &l.wrap {
                v["wrap"] = w.clone()
            }
            if s.kind == "path" && !l.d.is_empty() {
                let fit = l.fit(&self.path).or_else(|| {
                    let verso = pages.get(page)?;
                    let fit = l.fit(&mirror(&self.path, verso.bounds.width()))?;
                    page += 1;
                    Some(fit)
                });
                if let Some((p, w, h)) = fit {
                    origin = p;
                    width = w;
                    height = h;
                    v["d"] = json!(l.d);
                    if let Some(vb) = l.view_box {
                        v["viewBox"] = json!(vb)
                    }
                }
            }
        }
        if count > 1 {
            v["leaves"] = json!(count)
        }
        v["x"] = mm(origin.x);
        v["y"] = mm(origin.y);
        v["width"] = mm(width);
        v["height"] = mm(height);
        if s.kind == "roundRect" {
            v["radius"] = mm(s.radius)
        }
        if s.kind == "path" && v.get("d").is_none() {
            v["d"] = json!(s.d);
            v["viewBox"] = json!([rounded(width, 1000.), rounded(height, 1000.)])
        }
        (v, page)
    }
}
#[derive(PartialEq, Eq, Hash)]
struct Key {
    id: String,
    kind: &'static str,
    geometry: [u64; 5],
    d: String,
}
impl Key {
    fn new(label: Option<&Label>, s: &Hole) -> Self {
        let b = s.b;
        let geometry = [b.left, b.top, b.width(), b.height(), s.radius].map(|v| rounded(v, 10.).to_bits());
        Self { id: label.map(|l| l.id.clone()).unwrap_or_default(), kind: s.kind, geometry, d: s.d.clone() }
    }
}
impl<'a> Plates<'a> {
    pub fn cuts(self, ctx: &mut Context<'a>, pages: &[&Page]) -> Result<()> {
        let holes = self.holes.len();
        let total = holes + self.outlines.len();
        if total == 0 {
            return Ok(());
        }
        let mut by_key = IndexMap::new();
        for o in self.holes {
            checkpoint(ctx.cancel)?;
            let path = if o.page.is_multiple_of(2) { o.path } else { mirror(&o.path, pages[o.page].bounds.width()) };
            let Some(s) = Hole::classify(&path, o.item) else { continue };
            let key = Key::new(o.label.as_deref(), &s);
            let row =
                by_key.entry(key).or_insert_with(|| Leaf { shape: s, path, label: o.label, leaves: BTreeSet::new() });
            row.leaves.insert(o.page / 2);
        }
        let mut dies = IndexMap::<Value, (String, Vec<usize>)>::new();
        let mut ids = HashSet::new();
        let mut n = 0;
        for (key, row) in by_key {
            let mut leaves = row.leaves.iter().copied().peekable();
            while let Some(first) = leaves.next() {
                checkpoint(ctx.cancel)?;
                let mut count = 1;
                while leaves.peek() == Some(&(first + count)) {
                    leaves.next();
                    count += 1
                }
                let (mut shape, page) = row.place(first, count, pages);
                shape["id"] = json!(key.id);
                let (_, starts) = dies.entry(shape).or_insert_with(|| {
                    let base = if key.id.is_empty() { "die" } else { &key.id };
                    let mut id = if key.id.is_empty() {
                        n += 1;
                        format!("die-{n}")
                    } else {
                        key.id.clone()
                    };
                    let mut k = 2;
                    while !ids.insert(id.clone()) {
                        id = format!("{base}-{k}");
                        k += 1
                    }
                    (id, Vec::new())
                });
                starts.push(page);
            }
        }
        let count = dies.len();
        let mut cuts = Map::new();
        if count > 0 {
            let mut shapes = Vec::with_capacity(count);
            let mut placed = Vec::with_capacity(count);
            for (mut shape, (id, mut starts)) in dies {
                shape["id"] = json!(id);
                shapes.push(shape);
                starts.sort_unstable();
                let range = starts.into_iter().map(|p| p.to_string()).collect::<Vec<_>>().join(",");
                placed.push(json!({"pages":range,"die":id}))
            }
            cuts.insert("shapes".into(), Value::Array(shapes));
            cuts.insert("pages".into(), Value::Array(placed));
        }
        if let Some(first) = self.outlines.iter().find(|o| o.page.is_multiple_of(2)).or(self.outlines.first()) {
            let rtl = ctx.doc.resources.preferences.right_to_left;
            let selected = outline(first, pages, rtl);
            if self.outlines.iter().any(|o| outline(o, pages, rtl) != selected) {
                ctx.rep.add("dieOutlineVaries",Warning,"The die line cuts the leaves to different outlines: Postext cuts every leaf to one (the first recto's)",None);
            }
            if let Some((key, value)) = selected {
                cuts.insert(key.into(), value);
            }
        }
        if !cuts.is_empty() {
            ctx.config.insert("dieCuts".into(), Value::Object(cuts));
        }
        ctx.rep.count(
            "dieCuts",
            Info,
            "The die line is read as the book's die-cuts (holes, rounded corners, a shaped book), not as artwork",
            Some(&format!("{count} dies, {holes} holes")),
            total,
        );
        Ok(())
    }
}
