//! Printing plates and physical finishing. A dedicated die plate is
//! consumed before walking printable page content.
mod dies;
mod shapes;
use super::super::{
    geometry::{Bounds, Path},
    resources::{Color, ColorModel, ColorSpace, Paint, Swatch, label_pairs},
    spreads::{Item, ItemKind, Page},
};
use super::{
    setup::{mm, rounded},
    style::pt,
    *,
};
use crate::{
    Point, Transform,
    publication::ink::{Finish, is_die_line},
};
use Severity::*;
use indexmap::{IndexMap, IndexSet};
use std::collections::{BTreeSet, HashMap, HashSet};

fn label<'a>(c: &'a Color, key: &str) -> Option<&'a str> {
    c.label.as_ref()?.get(key).map(String::as_str)
}
fn die(s: &Swatch, c: &Color) -> bool {
    label(c, "postext:dieLine") == Some("true") || c.model == ColorModel::Spot && is_die_line(&s.name)
}
impl Context<'_> {
    fn print(&mut self, key: &str, v: Value) {
        let section = self.config.entry("print").or_insert_with(|| json!({}));
        section[key] = v;
    }
    pub fn inks(&mut self) {
        let mut seen = HashSet::new();
        let mut inks = Vec::new();
        let mut guessed = Vec::new();
        for s in self.doc.resources.swatches.values() {
            let Paint::Color(c) = &s.paint else { continue };
            if c.model != ColorModel::Spot || c.special.is_some() || die(s, c) || !seen.insert(&s.name) {
                continue;
            }
            // Invalid explicit labels suppress any inference from the name.
            let recorded = label(c, "postext:finish");
            let finish = match recorded {
                Some(v) => Finish::from_label(v),
                None => Finish::guess(&s.name),
            };
            let over = label(c, "postext:overprint");
            if finish.is_none() && over.is_none() {
                continue;
            }
            let mut ink = json!({"name":s.name});
            if let Some(f) = finish {
                let value = json!(f);
                if recorded.is_none() {
                    let mut msg = format!("{}: {}", s.name, value["kind"].as_str().unwrap_or_default());
                    if let Some(sheen) = value["sheen"].as_str() {
                        msg.push(' ');
                        msg.push_str(sheen)
                    }
                    guessed.push(msg)
                }
                ink["finish"] = value;
            }
            if let Some(v @ ("true" | "false")) = over {
                ink["overprint"] = json!(v == "true")
            }
            inks.push(ink);
        }
        if !guessed.is_empty() {
            self.rep.count("inkFinishGuessed",Info,"A spot ink's finish (metallic, foil, fluorescent, white, varnish) is read from its name: confirm it with the printer",Some(&guessed[..guessed.len().min(5)].join(", ")),guessed.len());
        }
        if !inks.is_empty() {
            self.print("inks", Value::Array(inks))
        }
    }
}

struct Plates<'a> {
    inks: IndexSet<&'a str>,
    layers: HashSet<&'a str>,
    first: Option<&'a Swatch>,
    weights: IndexMap<i64, usize>,
    open: usize,
    holes: Vec<Die<'a>>,
    outlines: Vec<Die<'a>>,
    remaining: usize,
}
struct Die<'a> {
    page: usize,
    path: Path,
    item: &'a Item,
    label: Option<std::sync::Arc<dies::Label>>,
}
impl<'a> Plates<'a> {
    fn new(doc: &'a Document) -> Self {
        let mut inks = IndexSet::new();
        for (id, s) in &doc.resources.swatches {
            if let Paint::Color(c) = &s.paint
                && c.special.is_none()
                && die(s, c)
            {
                inks.insert(id.as_str());
            }
        }
        for (id, s) in &doc.resources.swatches {
            if let Paint::Tint(t) = &s.paint
                && inks.contains(t.base.as_str())
            {
                inks.insert(id.as_str());
            }
        }
        let layers = doc.design.layers.iter().filter(|l| is_die_line(&l.name)).map(|l| l.id.as_str()).collect();
        Self {
            inks,
            layers,
            first: None,
            weights: IndexMap::new(),
            open: 0,
            holes: Vec::new(),
            outlines: Vec::new(),
            remaining: super::super::Limits::default().max_nodes,
        }
    }
    fn walk(
        &mut self,
        ctx: &mut Context<'a>,
        item: &'a Item,
        m: Transform,
        page: (usize, &Page),
        layer: Option<&'a str>,
        in_die: bool,
    ) -> Result<()> {
        checkpoint(ctx.cancel)?;
        let a = &item.props.attrs;
        let layer = item.layer.as_deref().or(layer);
        let stroke = a.get("StrokeColor").map(String::as_str).unwrap_or("");
        let fill = a.get("FillColor").map(String::as_str).unwrap_or("");
        let die = in_die
            || layer.is_some_and(|s| self.layers.contains(s))
            || self.inks.contains(stroke) && (matches!(fill, "" | "Swatch/None") || self.inks.contains(fill));
        if die {
            ctx.die_items.insert(std::ptr::from_ref(item));
        }
        if !item.children.is_empty() {
            for c in &item.children {
                self.walk(ctx, c, c.transform.then(m), page, layer, die)?
            }
            return Ok(());
        }
        if !die {
            return Ok(());
        }
        if let Some(w) = a.get("StrokeWeight").and_then(|v| v.parse::<f64>().ok()).filter(|w| w.is_finite() && *w > 0.)
        {
            *self.weights.entry(rounded(w * 1000., 1.) as i64).or_default() += 1
        }
        if self.first.is_none() {
            let swatches = &ctx.doc.resources.swatches;
            let base = swatches.get(stroke).and_then(|s| match &s.paint {
                Paint::Tint(t) => swatches.get(&t.base),
                _ => Some(s),
            });
            self.first = base.filter(|s| matches!(s.paint, Paint::Color(_)) && self.inks.contains(s.id.as_str()));
        }
        let label = dies::Label::read(item).map(std::sync::Arc::new);
        let (i, p) = page;
        for path in &item.paths {
            self.remaining = self
                .remaining
                .checked_sub(path.points.len())
                .ok_or_else(|| super::super::Error::new(super::super::Code::TooLarge, "Too many die path anchors"))?;
            if path.open || path.points.len() < 2 {
                self.open += 1;
                continue;
            }
            let path = path.transformed(m);
            let Some(b) = shapes::bounds(&path) else { continue };
            let row = Die { path, item, page: i, label: label.clone() };
            if b.left <= 1. && b.top <= 1. && b.right >= p.bounds.width() - 1. && b.bottom >= p.bounds.height() - 1. {
                self.outlines.push(row)
            } else {
                self.holes.push(row)
            }
        }
        Ok(())
    }
    fn line(&self, ctx: &mut Context<'a>) {
        let mut line = json!({});
        let swatch = self.first.or_else(|| {
            self.inks
                .iter()
                .find_map(|k| ctx.doc.resources.swatches.get(*k).filter(|s| matches!(s.paint, Paint::Color(_))))
        });
        if let Some(s) = swatch
            && let Paint::Color(c) = &s.paint
        {
            if s.name != "Die" {
                line["ink"] = json!(s.name)
            }
            let values = if c.space == ColorSpace::Cmyk {
                Some(c.value.as_slice())
            } else {
                c.alternate.as_ref().filter(|a| a.space == ColorSpace::Cmyk).map(|a| a.value.as_slice())
            };
            if let Some(&[c, m, y, k, ..]) = values
                && [c, m, y, k] != [0., 100., 0., 0.]
            {
                line["cmyk"] = json!({"c":c,"m":m,"y":y,"k":k})
            }
        }
        if let Some((&w, _)) = self.weights.iter().min_by_key(|(_, n)| std::cmp::Reverse(**n)) {
            let w = w as f64 / 1000.;
            if (w - 0.25).abs() > 1e-3 {
                line["width"] = pt(w)
            }
        }
        if ctx.doc.design.layers.iter().any(|l| !l.printable && self.layers.contains(l.id.as_str())) {
            line["output"] = json!("none")
        }
        if line != json!({}) {
            ctx.print("dieLine", line)
        }
    }
}
impl<'a> Context<'a> {
    pub fn die_cuts(&mut self) -> Result<()> {
        let mut plates = Plates::new(self.doc);
        if plates.inks.is_empty() && plates.layers.is_empty() {
            return Ok(());
        }
        self.palette.skipped.extend(plates.inks.iter().map(|s| s.to_string()));
        let pages: Vec<_> = self.doc.layout.pages().collect();
        let indices: HashMap<_, _> = pages.iter().enumerate().map(|(i, &p)| (std::ptr::from_ref(p), i)).collect();
        for spread in &self.doc.layout.spreads {
            for item in &spread.items {
                let m = item.transform;
                let Some(page) = item.extent(m).and_then(|b| spread.page_under(b)) else { continue };
                let Some(&i) = indices.get(&std::ptr::from_ref(page)) else { continue };
                plates.walk(self, item, m.then(page.page_matrix()), (i, page), None, false)?;
            }
        }
        for (i, &p) in pages.iter().enumerate() {
            checkpoint(self.cancel)?;
            for item in self.plan.items.master_items(p) {
                plates.walk(self, item.item, item.to_page, (i, p), None, false)?
            }
        }
        if plates.open > 0 {
            self.rep.count(
                "dieLineOpenPath",
                Warning,
                "An open path of the die line cuts nothing in Postext: a hole is a closed path",
                None,
                plates.open,
            )
        }
        plates.line(self);
        plates.cuts(self, &pages)
    }
}
