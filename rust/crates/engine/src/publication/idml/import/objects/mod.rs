//! Frame appearance from object style, ancestors and local overrides.
mod anchored;
use super::super::{
    resources::{Properties, StyleKind},
    spreads::Item,
    xml::Element,
};
use super::{editions::slug, style::pt, *};
use Severity::*;
pub(super) use anchored::size;
use indexmap::IndexSet;

#[derive(Clone, Debug)]
pub(super) struct FrameSetup<'a> {
    pub inset: [f64; 4],
    pub first: &'a str,
    pub minimum: f64,
    pub vertical: &'a str,
}
impl<'a> FrameSetup<'a> {
    fn layer(&mut self, p: &'a Properties, general: bool, baseline: bool) {
        let Some(pref) = p.properties.get("TextFramePreference") else { return };
        if general {
            let values = pref.property("InsetSpacing").and_then(Element::list_numbers);
            match values.as_deref() {
                Some(&[a, b, c, d]) => self.inset = [a, b, c, d],
                Some(&[x]) => self.inset = [x; 4],
                _ => {
                    if let Some(n) = pref.number("InsetSpacing") {
                        self.inset = [n; 4]
                    }
                }
            }
            if let Some(v) = pref.attr("VerticalJustification").filter(|s| !s.is_empty()) {
                self.vertical = v
            }
        }
        if baseline {
            if let Some(v) = pref.attr("FirstBaselineOffset").filter(|s| !s.is_empty()) {
                self.first = v
            }
            if let Some(v) = pref.number("MinimumFirstBaselineOffset") {
                self.minimum = v
            }
        }
    }
}
#[derive(Clone, Debug, Default)]
pub(super) struct BoxLook {
    pub fill: Option<Value>,
    pub stroke: Option<Value>,
    pub weight: f64,
    pub corners: [f64; 4],
    pub inset: [f64; 4],
    pub dashed: bool,
}
impl BoxLook {
    pub fn radius(&self) -> Value {
        let [a, b, c, d] = self.corners;
        if a == b && b == c && c == d {
            pt(a)
        } else {
            json!({"topLeft":pt(a),"topRight":pt(b),"bottomRight":pt(c),"bottomLeft":pt(d)})
        }
    }
}
#[derive(PartialEq, Eq, Hash)]
pub(super) struct Key {
    fill: String,
    stroke: String,
    weight: u64,
    corners: [u64; 4],
    inset: Option<[u64; 4]>,
    object: String,
}

impl<'p> Context<'p> {
    pub fn frame_setup<'a>(&self, item: &'a Item) -> FrameSetup<'a>
    where
        'p: 'a,
    {
        let mut prefs = FrameSetup { inset: [0.; 4], first: "AscentOffset", minimum: 0., vertical: "TopAlign" };
        if let Some(id) = &item.object_style {
            for s in self.doc.resources.styles.chain(StyleKind::Object, id) {
                let enabled = |k: &str| !s.props.attrs.get(k).is_some_and(|s| s == "false");
                prefs.layer(
                    &s.props,
                    enabled("EnableTextFrameGeneralOptions"),
                    enabled("EnableTextFrameBaselineOptions"),
                );
            }
        }
        prefs.layer(&item.props, true, true);
        if prefs.inset.iter().any(|v| !v.is_finite() || *v < 0.) {
            prefs.inset = [0.; 4]
        }
        if !prefs.minimum.is_finite() || prefs.minimum < 0. {
            prefs.minimum = 0.
        }
        prefs
    }
    pub fn item_props(&mut self, item: &Item) -> Properties {
        self.looks.resolver.computed(StyleKind::Object, item.object_style.as_deref().unwrap_or("")).merged(&item.props)
    }
    pub fn box_look(&mut self, item: &Item, place: &str) -> Result<BoxLook> {
        let p = self.item_props(item);
        let attr = |k: &str| p.attrs.get(k).map(String::as_str);
        let num = |k: &str| attr(k)?.parse::<f64>().ok().filter(|v| v.is_finite());
        let weight = num("StrokeWeight").unwrap_or(0.);
        let fill = self.palette.color(&mut self.rep, attr("FillColor"), num("FillTint"), Some(place))?;
        let stroke = if weight > 0. {
            self.palette.color(&mut self.rep, attr("StrokeColor"), num("StrokeTint"), Some(place))?
        } else {
            None
        };
        let corners = ["TopLeft", "TopRight", "BottomRight", "BottomLeft"].map(|name| {
            if matches!(attr(&format!("{name}CornerOption")), None | Some("" | "None")) {
                0.
            } else {
                num(&format!("{name}CornerRadius")).unwrap_or(0.)
            }
        });
        let odd: IndexSet<_> = ["TopLeft", "TopRight", "BottomLeft", "BottomRight"]
            .iter()
            .filter_map(|k| attr(&format!("{k}CornerOption")))
            .filter(|s| !matches!(*s, "" | "None" | "RoundedCorner"))
            .collect();
        if !odd.is_empty() {
            self.rep.add(
                "cornerShapes",
                Warning,
                "Corner shapes other than rounded (bevel, inset, fancy) are set as rounded corners",
                Some(&odd.into_iter().collect::<Vec<_>>().join(", ")),
            )
        }
        let kind = if p.properties.contains_key("StrokeType") {
            String::new()
        } else {
            attr("StrokeType").unwrap_or("").to_ascii_lowercase()
        };
        let inset = if item.text_frame.is_some() { self.frame_setup(item).inset } else { [0.; 4] };
        if !item.effects.is_empty() {
            self.rep.add("effects",Loss,"Effects on an object (drop shadow, glow, feather, bevel) are not drawn: the object keeps its fill and stroke, flat (Postext has no effects)",Some(&format!("{} ({place})",item.effects.join(", "))));
        }
        if item.opacity < 100. {
            self.rep.add(
                "opacity",
                Loss,
                "A transparent object is drawn opaque: Postext frames and boxes have no opacity",
                Some(&format!("{}% ({place})", item.opacity)),
            )
        }
        if let Some(mode) = item.blend_mode.as_deref().filter(|s| !matches!(*s, "" | "Normal")) {
            self.rep.add(
                "blendMode",
                Loss,
                "A blending mode is not carried: the object is painted over what lies under it",
                Some(&format!("{mode} ({place})")),
            )
        }
        Ok(BoxLook {
            weight: if stroke.is_some() { weight } else { 0. },
            fill,
            stroke,
            corners,
            inset,
            dashed: kind.contains("dash") || kind.contains("dot"),
        })
    }
    pub fn callout(&mut self, item: &Item, look: &BoxLook, padding: bool) -> String {
        let object =
            item.object_style.as_ref().and_then(|k| self.doc.resources.styles.object.get(k)).filter(|s| !s.root);
        let hex = |v: &Option<Value>| v.as_ref().and_then(|v| v["hex"].as_str()).unwrap_or_default().to_owned();
        let key = Key {
            fill: hex(&look.fill),
            stroke: hex(&look.stroke),
            weight: look.weight.to_bits(),
            corners: look.corners.map(f64::to_bits),
            inset: padding.then(|| look.inset.map(f64::to_bits)),
            object: object.map(|v| v.id.clone()).unwrap_or_default(),
        };
        if let Some(v) = self.callouts.get(&key) {
            return v["id"].as_str().expect("assigned style").into();
        }
        let named = object.filter(|s| !s.name.starts_with('['));
        let id = self.style_ids.take(&slug(named.map_or("frame", |v| &v.name), "frame", false));
        let name = named.map_or_else(|| "Frame".into(), |s| s.path());
        let [a, b, c, d] = if padding { look.inset } else { [0.; 4] };
        let border = if let Some(stroke) = &look.stroke {
            json!({"enabled":true,"color":stroke,"width":pt(look.weight)})
        } else {
            json!({"enabled":false})
        };
        let mut style = json!({"id":id,"name":name,"backgroundEnabled":look.fill.is_some(),"border":border,"borderRadius":look.radius(),
            "padding":{"top":pt(a),"left":pt(b),"bottom":pt(c),"right":pt(d)},"stripe":{"enabled":false},"icon":{"kind":"none"},"marginTop":pt(0.),"marginBottom":pt(0.)});
        if let Some(fill) = &look.fill {
            style["background"] = fill.clone()
        }
        if look.dashed {
            self.rep.add("dashedStroke", Warning, "A dashed or dotted stroke on a frame is drawn solid", Some(&name))
        }
        self.callouts.insert(key, style);
        id
    }
}
