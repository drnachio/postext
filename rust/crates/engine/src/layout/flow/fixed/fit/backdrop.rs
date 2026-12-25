//! Name the boxes of a laid sheet for the decoration of its template.
use super::{BoxContent, SheetBuilder, design};
use crate::{
    Point, Rect, Transform, WritingMode,
    layout::flow::fixed::Sheet,
    style::array,
    vdt::{Backdrop, Fragment, Image, Laid, Object, Place, Role},
};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

/// The frames where the connectors of a template look for a point.
fn aims(elements: &[Value]) -> impl Iterator<Item = &str> {
    elements.iter().filter(|e| e["kind"] == "connector").flat_map(|e| {
        let to = &e["to"];
        let ends = to.as_array().map_or(std::slice::from_ref(to), Vec::as_slice);
        ends.iter().chain([&e["from"]]).filter_map(|end| {
            end["anchor"].as_str().filter(|a| !a.is_empty())?;
            end["to"].as_str()?.strip_prefix('#')
        })
    })
}

/// From the fractions of a whole picture to its page.
fn on_page(f: &Fragment, image: &Image) -> Option<Transform> {
    let part = image.crop.unwrap_or(Rect::new(0., 0., 1., 1.));
    let whole = |v: f64| if v > 0. { v } else { 1. };
    let b = image.bounds;
    let (w, h) = (b.width / whole(part.width), b.height / whole(part.height));
    (w > 0. && h > 0.).then(|| Transform([w, 0., 0., h, b.x - part.x * w, b.y - part.y * h]).then(f.transform))
}

impl SheetBuilder<'_> {
    /// Distance of each half from the left of the sheet, and of the trim of
    /// the first page in writing order, where the boxes stand from.
    fn offsets(&self) -> ([f64; 2], f64) {
        let page = &self.input.page;
        let reversed = page.mirrored_flow || page.writing == WritingMode::VerticalRl;
        let pair = self.input.plan.template.spread();
        let offsets = [0, 1].map(|half| {
            let second = (half == 1) != design::reverse_sides(page);
            if pair && second != reversed { page.width } else { 0. }
        });
        (offsets, if pair && reversed { page.width } else { 0. })
    }

    /// What the checks of a laid sheet need of its template.
    pub(super) fn laid(&self) -> Arc<Laid> {
        let page = &self.input.page;
        let template = &self.input.plan.template;
        let (offsets, first) = self.offsets();
        let axes = page.page_to_flow(page.trim());
        let across = if page.writing.vertical() { Point::new(0., page.width) } else { Point::new(page.width, 0.) };
        let sheet = [page.trim(), page.bleed()].map(|r| {
            let r = axes.bounds(r);
            if template.spread() { r.union(r.translate(across)) } else { r }
        });
        let maps = offsets.map(|x| Transform::translation(Point::new(x - first, 0.)).then(axes));
        Arc::new(Laid { template: template.clone(), groups: self.placement.groups.clone(), sheet, maps })
    }

    /// Keep the boxes with the pages of a sheet whose template has a
    /// decoration.
    pub(super) fn back(&self, sheets: &mut [Sheet], boxes: &[BoxContent]) {
        let input = self.input;
        let template = &input.plan.template;
        let elements = array(&template.settings()["decoration"]["elements"]);
        // Only a frame that draws no box leaves its lines to the decoration.
        let lined = |(k, f): (usize, &Value)| {
            let empty = boxes[k].columns.iter().all(|c| c.pieces.is_empty());
            f["rules"].is_object() && empty && !self.boxed(boxes, k) && !self.placement.skip(k)
        };
        let lined: Vec<_> = (0..).zip(template.frames()).filter(|&e| lined(e)).collect();
        if elements.is_empty() && lined.is_empty() {
            return;
        }
        let page = &input.page;
        let pair = template.spread();
        // The boxes stand from the trim of the first page in writing order.
        let (offsets, first) = self.offsets();
        let across = |r: Rect, by: f64| r.translate(Point::new(by, 0.));
        let spread = pair.then(|| {
            let both = |r: Rect| r.union(across(r, page.width));
            let halves = [0, 1].map(|half| across(page.content_area(input.at + half), offsets[half]));
            [both(page.trim()), both(page.bleed()), halves[0].union(halves[1])]
        });
        let declared = elements.iter().any(|e| e["pin"] == true).then(|| {
            let mut sizing = super::measurements(input, self.stories);
            for (height, f) in sizing.heights.iter_mut().zip(template.frames()) {
                if f["minHeight"].is_object() {
                    *height = 0.;
                }
            }
            sizing.resolve(input, self.geometry.styles.body.text.size).rects
        });
        let mut places = BTreeMap::new();
        for (k, f) in template.frames().iter().enumerate() {
            if self.placement.skip(k) {
                continue;
            }
            let content = &boxes[k];
            let leaves = content.to.is_some() && content.columns.iter().all(|c| c.pieces.is_empty());
            let collapsed = leaves || self.placement.hidden.contains(&k);
            let vacant = f["optional"] == true && content.story.is_none() && content.from.is_none();
            let rect = across(self.placement.rects[k], first);
            let own = declared.as_ref().map_or(rect, |d| across(d[k], first));
            let name: Arc<str> = f["name"].as_str().unwrap_or_default().into();
            places.insert(name, Place { rect, declared: own, collapsed, absent: collapsed || vacant });
        }
        let mut rules = vec![];
        for (k, f) in lined {
            let path: Arc<str> = format!("{}/rules", f["configPath"].as_str().unwrap_or_default()).into();
            let mut rect = self.placement.rects[k];
            if places.get(f["name"].as_str().unwrap_or_default()).is_some_and(|p: &Place| p.collapsed) {
                rect.height = 0.;
            }
            let lines = input.formats[k].ruled(f, rect, 1., (page.dpi, self.geometry.styles.body.text.size));
            rules.extend(lines.into_iter().map(|(r, color)| (across(r, first), color, path.clone())));
        }
        let physical = page.flow_to_page(page.trim());
        for (i, record) in input.modules.iter().flat_map(|m| m.definitions.iter().enumerate()) {
            if let Some(r) = self.placement.modules.get(i).copied().flatten() {
                let rect = across(physical.bounds(r), first);
                let place = Place { rect, declared: rect, collapsed: false, absent: false };
                places.entry(record.name.clone()).or_insert(place);
            }
        }
        let mut headings = vec![];
        for sheet in sheets.iter() {
            for frame in sheet.info.frames.iter().filter(|f| f.facing.is_none()) {
                let held = sheet.fragments[frame.fragments.clone()].iter();
                let titles = held.filter(|f| matches!(f.role, Role::Heading(_)) && f.first_line == 0);
                headings.extend(titles.map(|f| (frame.name.clone(), f.block)));
            }
        }
        let mut pictures = BTreeMap::new();
        for name in aims(elements) {
            let base = name.strip_suffix("[*]");
            for sheet in sheets.iter() {
                let offset = Transform::translation(Point::new(offsets[sheet.info.half.unwrap_or(0)], 0.));
                for frame in sheet.info.frames.iter().filter(|f| f.facing.is_none()) {
                    let own = &*frame.name == name
                        || base.is_some_and(|b| crate::composed::member(&frame.name).is_some_and(|(n, _)| n == b));
                    if !own || pictures.contains_key(&frame.name) {
                        continue;
                    }
                    let held = sheet.fragments[frame.fragments.clone()].iter();
                    let list: Box<[_]> = held
                        .filter_map(|f| match f.object.as_deref()? {
                            Object::Image(i) => Some((i.id.clone(), on_page(f, i)?.then(offset))),
                            _ => None,
                        })
                        .collect();
                    pictures.insert(frame.name.clone(), list);
                }
            }
        }
        let backdrop = Backdrop {
            template: template.clone(),
            spread,
            offsets,
            places,
            rules: rules.into(),
            headings: headings.into(),
            pictures,
        };
        let backdrop = Arc::new(backdrop);
        for sheet in sheets {
            if let Some(info) = Arc::get_mut(&mut sheet.info) {
                info.backdrop = Some(backdrop.clone());
            }
        }
    }
}
