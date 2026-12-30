//! The connectors of a page template: which boxes their ends reach, and
//! what is reported of the ends that reach none.
use super::{Fields, Master, typeset::Text};
use crate::{
    Color, Diagnostic, Document, Rect,
    layout::design::{
        art::{Layout, Placed, ink},
        connector::{End, connector},
        geometry::{Order, Target},
    },
    style::array,
    vdt::{Backdrop, HeadingContent, HeadingElement, ReflowChange, ReflowEvent},
};
use serde_json::Value;
use std::sync::Arc;

/// Colour of a connector that names none, an entry of the palette.
const MAIN: (&str, &str) = ("main-color", "#295AA3");

pub(super) struct Ends<'a> {
    pub doc: &'a Document,
    pub back: &'a Backdrop,
    pub order: &'a Order<'a>,
    pub boxes: &'a [Option<Rect>],
    /// From the sheet to this page.
    pub shift: crate::Point,
    pub issues: &'a mut Vec<Diagnostic>,
    /// The ends that connectors leave out.
    pub loose: &'a mut Vec<ReflowEvent>,
}

/// Where a point of a frame's picture is.
enum Aim {
    At(crate::Point),
    /// The frame cuts it off.
    Hidden,
    /// The first picture of the frame, if any, and the points it has.
    Unknown(Option<Arc<str>>, Vec<String>),
}

impl Ends<'_> {
    fn aim(&self, frame: &str, anchor: &str) -> Aim {
        let mut first = None;
        for (id, map) in self.back.pictures.get(frame).into_iter().flatten() {
            let Some(resource) = self.doc.resource(id) else { continue };
            let anchors = array(&resource.metadata()["anchors"]);
            first.get_or_insert_with(|| {
                (id.clone(), anchors.iter().filter_map(|a| a["id"].as_str().map(str::to_owned)).collect())
            });
            let Some(at) = anchors.iter().find(|a| a["id"] == anchor) else { continue };
            let Some((x, y)) = at["x"].as_f64().zip(at["y"].as_f64()) else { continue };
            let p = map.apply(crate::Point::new(x, y));
            let shown = self.back.place(frame, false).is_none_or(|r| r.expand(0.5).contains(p));
            return if shown { Aim::At(p) } else { Aim::Hidden };
        }
        let (id, known) = first.unzip();
        Aim::Unknown(id, known.unwrap_or_default())
    }

    fn leave(&mut self, id: &str, frame: &str) {
        let change = ReflowChange::Unconnected;
        self.loose.push(ReflowEvent { frame: frame.into(), change, cause: Some(id.into()) });
    }

    fn end<'v>(&mut self, e: &Value, spec: &'v Value, name: &str) -> Option<End<'v>> {
        let own = match self.order.relative(&format!("#{name}"), self.boxes) {
            Some(Target::Element(r) | Target::Frame(r)) => Some(r),
            None => None,
        };
        let id = e["id"].as_str().unwrap_or_default();
        let place = self.back.places.get(name).filter(|p| !p.absent);
        let frame = place.map(|p| if e["pin"] == true { p.declared } else { p.rect }.translate(self.shift));
        let Some(bounds) = own.or(frame) else {
            self.leave(id, name);
            return None;
        };
        let anchor = spec["anchor"].as_str().filter(|a| own.is_none() && !a.is_empty());
        let Some(anchor) = anchor else { return Some(End { bounds, spec }) };
        match self.aim(name, anchor) {
            Aim::At(p) => {
                let p = p + self.shift;
                Some(End { bounds: Rect::new(p.x, p.y, 0., 0.), spec })
            }
            Aim::Hidden => {
                self.leave(id, name);
                None
            }
            Aim::Unknown(resource, known) => {
                let owner = resource.as_deref().unwrap_or_default().to_owned();
                let picture = resource.map_or_else(|| format!("frame {name}"), |r| format!("{r} in frame {name}"));
                let names = if known.is_empty() { "none".into() } else { known.join(", ") };
                let message = format!("connector {id} looks for {anchor} on {picture}, which has {names}");
                let mut found = Diagnostic::warning("labelAnchorUnknown", message)
                    .with("resourceId", owner)
                    .with("anchor", anchor)
                    .with("known", known)
                    .with("connector", id)
                    .with("frame", name);
                if let Some(locale) = self.doc.config()["locale"].as_str().filter(|s| !s.is_empty()) {
                    found = found.with("locale", locale);
                }
                self.issues.push(found);
                None
            }
        }
    }

    /// Draw one connector, unless nothing is left at one of its sides.
    pub fn draw(&mut self, layout: &Layout<'_>, e: &Value) -> Option<Text> {
        let name = |end: &Value| end["to"].as_str()?.strip_prefix('#').map(str::to_owned);
        let from = &e["from"];
        let from = self.end(e, from, &name(from)?)?;
        let written = &e["to"];
        let mut to = vec![];
        for spec in written.as_array().map_or(std::slice::from_ref(written), Vec::as_slice) {
            let Some(name) = name(spec) else { continue };
            let Some(base) = name.strip_suffix("[*]") else {
                to.extend(self.end(e, spec, &name));
                continue;
            };
            let mut items: Vec<_> = self
                .back
                .places
                .keys()
                .filter_map(|n| {
                    let (b, item) = crate::composed::member(n)?;
                    (b == base).then(|| (item, n.clone()))
                })
                .collect();
            items.sort_unstable();
            for (_, name) in items {
                to.extend(self.end(e, spec, &name));
            }
        }
        let main = serde_json::json!({"hex": MAIN.1, "paletteId": MAIN.0});
        let color = if e["color"].is_null() { &main } else { &e["color"] };
        let paint = layout.color(color).unwrap_or(Color::BLACK);
        let sizes = (layout.styles.page.dpi, layout.styles.body.text.size);
        let (shapes, markers) = connector(e, &from, &to, sizes, layout.frames.start_right, paint);
        if shapes.is_empty() {
            return None;
        }
        let bounds = crate::paint::area(&shapes);
        let element = HeadingElement {
            id: e["id"].as_str().unwrap_or_default().into(),
            source: None,
            metadata: None,
            href: None,
            effect: None,
            base: None,
            ink: layout.source.palette(color).or_else(|| ink(color)),
            bounds,
            content: HeadingContent::Drawing(shapes.into()),
        };
        let placed = Placed { bounds, family: None, element, lines: vec![], initial: None };
        Some(Text {
            placed,
            markers: (!markers.is_empty()).then(|| markers.into()),
            issues: Arc::default(),
            content: None,
        })
    }
}

/// Values that an element of a decoration prints, with the attributes of
/// the module it belongs to.
pub(super) fn own<'a>(
    master: &Master<'_>,
    page: Option<&'a crate::ComposedPage>,
    fields: Fields<'a>,
    i: usize,
) -> Fields<'a> {
    let module = master.module(i).and_then(|name| Some(page?.module(name)?.attrs.as_ref()));
    Fields { module, ..fields }
}
