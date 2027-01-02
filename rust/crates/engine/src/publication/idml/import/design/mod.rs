//! Design elements shared by reflow, independent page templates and
//! running heads. Editable wording is carried as chapter attributes.
mod masters;
mod text;
use super::super::{
    format::Capitalization,
    geometry::{Bounds, Path, decompose, path_extent, rectangle},
    spreads::{Item, ItemKind, Page, Side},
};
use super::{
    frames::story,
    looks::{Role, own_text},
    pictures::Picture,
    setup::rounded,
    style::pt,
    *,
};
use crate::{Point, Transform};
use Severity::*;
use indexmap::IndexMap;
use std::fmt::Write;
pub(super) type Words = IndexMap<String, String>;
pub(super) struct Element<'b> {
    pub m: Transform,
    pub id: String,
    pub parity: Option<&'static str>,
    pub place: &'b str,
}
impl<'a> Element<'a> {
    pub fn new(m: Transform, id: String, place: &'a str) -> Self {
        Self { m, id, place, parity: None }
    }
    fn base(&self, kind: &str, b: Bounds) -> Value {
        let mut v = base(kind, &self.id, b);
        if let Some(parity) = self.parity {
            v["parity"] = json!(parity)
        }
        v
    }
}
pub(super) fn base(kind: &str, id: &str, b: Bounds) -> Value {
    json!({"kind":kind,"id":id,"pin":true,"reserve":false,"placement":place(b,"page")})
}
pub(super) fn place(b: Bounds, to: &str) -> Value {
    json!({"anchor":{"to":to,"edge":"top-left"},"offset":{"x":pt(b.left),"y":pt(b.top)},"size":{"width":pt(b.width()),"height":pt(b.height())}})
}
pub(super) fn path_data(paths: &[Path], b: Bounds) -> String {
    let p = |v: Point| format!("{} {}", rounded(v.x - b.left, 100.), rounded(v.y - b.top, 100.));
    let mut d = String::new();
    for path in paths {
        let pts = &path.points;
        let Some(first) = pts.first() else { continue };
        let _ = write!(d, "M{}", p(first.anchor));
        for n in 1..=pts.len() {
            if n == pts.len() && path.open {
                break;
            }
            let a = pts[n - 1];
            let b = pts[n % pts.len()];
            if a.right == a.anchor && b.left == b.anchor {
                let _ = write!(d, "L{}", p(b.anchor));
            } else {
                let _ = write!(d, "C{} {} {}", p(a.right), p(b.left), p(b.anchor));
            }
        }
        if !path.open {
            d.push('Z')
        }
    }
    d
}
impl<'a> Context<'a> {
    pub fn shape(&mut self, item: &'a Item, o: &Element<'_>) -> Result<Option<Value>> {
        if path_extent(&item.paths, Transform::IDENTITY).is_none() {
            return Ok(None);
        }
        let look = self.box_look(item, o.place)?;
        let paths: Vec<_> = item.paths.iter().map(|p| p.transformed(o.m)).collect();
        let Some(mut b) = path_extent(&paths, Transform::IDENTITY) else { return Ok(None) };
        if b.width() <= 0. && b.height() <= 0. {
            return Ok(None);
        }
        let d = decompose(o.m);
        let upright = (d.rotation % 90.).abs() < 0.01 && d.shear.abs() < 0.01;
        let line = item.kind == ItemKind::GraphicLine || matches!(&item.paths[..],[p] if p.open && p.points.len()==2);
        let w = look.weight;
        if line {
            let Some(stroke) = &look.stroke else { return Ok(None) };
            let props = self.item_props(item);
            if ["LeftLineEnd", "RightLineEnd"]
                .into_iter()
                .any(|k| props.attrs.get(k).is_some_and(|s| !s.is_empty() && s != "None"))
            {
                self.rep.add("lineEnds", Warning, "Arrowheads and other line ends are not drawn", Some(o.place))
            }
            let horizontal = b.height() < 0.01;
            if (horizontal || b.width() < 0.01) && !look.dashed {
                if horizontal {
                    b.bottom = b.top + w / 2.;
                    b.top -= w / 2.
                } else {
                    b.right = b.left + w / 2.;
                    b.left -= w / 2.
                }
                let mut v = o.base("rule", b);
                v["direction"] = json!(if horizontal { "horizontal" } else { "vertical" });
                v["color"] = stroke.clone();
                v["thickness"] = pt(w);
                return Ok(Some(v));
            }
            b.right = b.right.max(b.left + 0.01);
            b.bottom = b.bottom.max(b.top + 0.01);
        } else if look.fill.is_none() && look.stroke.is_none() {
            return Ok(None);
        } else if upright && rectangle(&item.paths).is_some() {
            let mut v = o.base("box", b);
            let mut style = json!({});
            if look.corners.iter().any(|r| *r > 0.) {
                style["borderRadius"] = look.radius()
            }
            if let Some(color) = look.fill {
                style["backgroundColor"] = color
            }
            if let Some(color) = look.stroke {
                style["borderColor"] = color;
                style["borderWidth"] = pt(w)
            }
            v["style"] = style;
            return Ok(Some(v));
        }
        let mut v = o.base("path", b);
        v["d"] = json!(path_data(&paths, b));
        v["viewBox"] = json!([rounded(b.width(), 100.), rounded(b.height(), 100.)]);
        v["preserveAspectRatio"] = json!("none");
        if !line && let Some(color) = look.fill {
            v["fill"] = color
        }
        if let Some(color) = look.stroke {
            v["stroke"] = color;
            v["width"] = pt(w)
        }
        if line && look.dashed {
            v["dash"] = json!([pt(w * 3.), pt(w * 2.)])
        }
        Ok(Some(v))
    }
    pub fn master(&mut self, item: &'a Item, o: Element<'_>, words: &mut Words, out: &mut Vec<Value>) -> Result<()> {
        self.master_paths(item, o, words, out, None)
    }

    pub fn master_paths(
        &mut self,
        item: &'a Item,
        o: Element<'_>,
        words: &mut Words,
        out: &mut Vec<Value>,
        mut paths: Option<&mut Vec<(&'a Item, Transform)>>,
    ) -> Result<()> {
        checkpoint(self.cancel)?;
        if self.die_items.contains(&std::ptr::from_ref(item)) {
            return Ok(());
        }
        let hidden_layer = item
            .layer
            .as_deref()
            .is_some_and(|layer| self.doc.design.layers.iter().any(|l| l.id == layer && !l.visible));
        let flags = StoryFlags {
            hidden: !item.visible,
            hidden_layer: hidden_layer && (item.visible || self.opt.hidden_objects),
            nonprinting: item.nonprinting,
            ..Default::default()
        };
        if let Some((id, msg)) = plan::exclusion(flags, self.opt) {
            self.rep.add(id, Info, msg, Some(o.place));
            return Ok(());
        }
        if !item.children.is_empty() {
            for (n, c) in item.children.iter().enumerate() {
                self.master_paths(
                    c,
                    Element { m: c.transform.then(o.m), id: format!("{}-{}", o.id, n + 1), ..o },
                    words,
                    out,
                    paths.as_deref_mut(),
                )?
            }
            return Ok(());
        }
        if !item.text_paths.is_empty() {
            if let Some(paths) = paths {
                paths.push((item, o.m));
            } else {
                self.rep.add(
                    "masterTextOnPath",
                    Loss,
                    "Text set on a path of a master item is left out: the page shows the path's shape without its words",
                    Some(o.place),
                )
            }
        }
        let Some(b) = path_extent(&item.paths, Transform::IDENTITY) else { return Ok(()) };
        let p = o.m.apply(Point::new(b.left, b.top));
        let q = o.m.apply(Point::new(b.right, b.bottom));
        let Some(b) = Bounds::of([p, q]) else { return Ok(()) };
        if item.graphic.is_some() {
            if let Some(id) = self.picture(item, Picture::default())? {
                let mut v = o.base("image", b);
                v["resourceId"] = json!(id);
                v["decorative"] = json!(decorative(item));
                v["fit"] = json!("cover");
                out.push(v)
            }
            return Ok(());
        }
        if let Some(shape) = self.shape(item, &o)? {
            out.push(shape)
        }
        if let Some(story) = story(item).and_then(|id| self.doc.stories.get(id))
            && let Some(v) = self.master_text(item, &o, words, b, &story.paragraphs)?
        {
            out.push(v)
        }
        Ok(())
    }
}
pub(super) fn decorative(item: &Item) -> bool {
    item.alt_text.as_deref().is_none_or(str::is_empty)
}
