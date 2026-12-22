//! Source-space annotations and their projection through the fitted art.
use super::super::placement::{Anchor, ArtKind, Obstacle, PanelArea, Zone};
use crate::{
    Document, Error, Point, Rect, Result,
    comics::{PanelBox, PlacedPicture, point_in_polygon, polygon::length},
    media::crop::rect,
};
use serde_json::Value;
use std::sync::Arc;

/// One named point on the original picture. Coordinates are fractions
/// of the uncropped, unmirrored resource. The reserved name `sfx`
/// is a location for a sound effect and has no face guard.
#[derive(Clone, Debug, PartialEq)]
pub struct Speaker {
    /// Cast or effect identifier.
    pub id: Arc<str>,
    /// Preferred end of a speech tail.
    pub mouth: Point,
    /// Optional target for a thought balloon.
    pub head: Option<Point>,
    /// Optional rectangle occupied by the speaker's face.
    pub face: Option<Rect>,
}

/// Additional project metadata for a panel image. The source crop,
/// dimensions and safe area already belong to [`crate::comics::Picture`].
/// The caller may supply these annotations without any image decoding.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArtNotes {
    /// Speaker and sound effect anchors in declaration order.
    pub anchors: Vec<Speaker>,
    /// Bystander faces, without a corresponding speaker.
    pub faces: Vec<Rect>,
    /// Other regions of the art to protect.
    pub avoid: Vec<Rect>,
}

fn invalid() -> Error {
    Error::Configuration("invalid comic art annotation".into())
}
fn point(value: &Value) -> Result<Point> {
    Ok(Point::new(value["x"].as_f64().ok_or_else(invalid)?, value["y"].as_f64().ok_or_else(invalid)?))
}
fn region(value: &Value) -> Result<Rect> {
    rect(value).filter(|r| r.is_valid()).ok_or_else(invalid)
}
fn entries(v: &Value) -> Result<&[Value]> {
    if v.is_null() { Ok(&[]) } else { v.as_array().map(Vec::as_slice).ok_or_else(invalid) }
}
impl ArtNotes {
    /// Read the annotation fields on a bitmap or SVG resource.
    pub fn read(resource: &Value) -> Result<Self> {
        let anchors = entries(&resource["anchors"])?;
        let faces = entries(&resource["faces"])?;
        let avoid = entries(&resource["avoid"])?;
        check_count(anchors.len() + faces.len() + avoid.len())?;
        let anchors = anchors
            .iter()
            .map(|a| {
                Ok(Speaker {
                    id: a["id"].as_str().ok_or_else(invalid)?.into(),
                    mouth: point(a)?,
                    head: (!a["head"].is_null()).then(|| point(&a["head"])).transpose()?,
                    face: (!a["face"].is_null()).then(|| region(&a["face"])).transpose()?,
                })
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            anchors,
            faces: faces.iter().map(region).collect::<Result<_>>()?,
            avoid: avoid.iter().map(region).collect::<Result<_>>()?,
        })
    }
    /// Look up the annotations of an open document. A resource with no
    /// record in the project has no extra protected areas.
    pub fn lookup(doc: &Document, id: &str) -> Result<Self> {
        doc.resource(id).map_or_else(|| Ok(Self::default()), |v| Self::read(v.metadata()))
    }
}

fn check_count(n: usize) -> Result<()> {
    if n > 65_536 { Err(Error::Limit("comic art annotations")) } else { Ok(()) }
}

fn face_guard(f: Rect) -> Rect {
    let up = 0.4 * f.height;
    let side = 0.2 * f.width;
    Rect::new(f.x - side, f.y - up, f.width + 2. * side, f.height + up)
}

fn guard(a: &Anchor, em: f64) -> Rect {
    if let Some(f) = a.face {
        return face_guard(f);
    }
    let m = a.mouth;
    let h = a.head.unwrap_or(m);
    let d = length(Point::new(h.x - m.x, h.y - m.y));
    let size = if d > 0.5 * em { (2.4 * d).max(3.3 * em) } else { 3.3 * em };
    let half = (1.6 * em).max(0.5 * size);
    let top = m.y.min(h.y) - (2.9 * em).max(0.95 * size);
    Rect::new((m.x + h.x) / 2. - half, top, 2. * half, m.y.max(h.y) + 0.7 * em - top)
}

fn below(f: Rect, id: Arc<str>) -> Zone {
    Zone {
        bounds: Rect::new(f.x - 0.3 * f.width, f.bottom(), 1.6 * f.width, 2. * f.height),
        weight: Some(1.5),
        owner: Some(id),
    }
}

// Keep geometry shared until a later panel can actually reach it.
// A neighbouring panel needs only the hard regions and the hair guards.
#[derive(Default)]
pub(super) struct Projected {
    anchors: Vec<Anchor>,
    faces: Vec<Rect>,
    avoid: Vec<Obstacle>,
    soft: Vec<Zone>,
}

impl Projected {
    pub fn read(panel: &PanelBox, art: &PlacedPicture, notes: ArtNotes, em: f64) -> Result<Self> {
        let map = &art.placement;
        check_count(notes.anchors.len() + notes.faces.len() + notes.avoid.len())?;
        let anchors: Vec<_> = notes
            .anchors
            .into_iter()
            .map(|a| {
                let mouth = map.point(a.mouth);
                Anchor {
                    id: a.id,
                    mouth,
                    head: a.head.map(|p| map.point(p)),
                    face: a.face.map(|f| map.rect(f)),
                    visible: point_in_polygon(&panel.polygon, mouth),
                }
            })
            .collect();
        let faces: Vec<_> = notes.faces.into_iter().map(|f| map.rect(f)).collect();
        let speakers = || anchors.iter().filter(|a| &*a.id != "sfx");
        let mut soft = Vec::new();
        if let Some(r) = art.picture.safe_area
            && notes.avoid.is_empty()
            && faces.is_empty()
            && !anchors.iter().any(|a| a.face.is_some())
        {
            soft.push(Zone { bounds: map.rect(r), owner: None, weight: None });
        }
        let mut avoid = Vec::with_capacity(notes.avoid.len() + anchors.len() + faces.len());
        avoid.extend(notes.avoid.into_iter().map(|r| Obstacle { bounds: map.rect(r), guard: false }));
        let size = 0.22 * panel.bounds.width.min(panel.bounds.height);
        for a in speakers() {
            avoid.push(Obstacle { bounds: guard(a, em), guard: true });
            if a.face.is_none() {
                soft.push(Zone {
                    bounds: Rect::new(a.mouth.x - 0.45 * size, a.mouth.y - 1.05 * size, 0.9 * size, 1.25 * size),
                    weight: Some(1.5),
                    owner: None,
                });
            }
        }
        soft.extend(speakers().filter_map(|a| Some(below(a.face?, a.id.clone()))));
        for (i, &f) in faces.iter().enumerate() {
            avoid.push(Obstacle { bounds: face_guard(f), guard: true });
            soft.push(below(f, format!("bystander face {i}").into()));
        }
        Ok(Self { anchors, faces, avoid, soft })
    }
    pub fn apply(&self, area: &mut PanelArea) {
        area.anchors.clone_from(&self.anchors);
        area.faces.clone_from(&self.faces);
        area.avoid.clone_from(&self.avoid);
        area.soft.clone_from(&self.soft);
    }
    pub fn regions(&self) -> impl Iterator<Item = (Rect, ArtKind)> + '_ {
        self.anchors
            .iter()
            .filter(|a| &*a.id != "sfx")
            .filter_map(|a| a.face)
            .chain(self.faces.iter().copied())
            .map(|r| (r, ArtKind::Face))
            .chain(self.avoid.iter().map(|o| (o.bounds, if o.guard { ArtKind::Guard } else { ArtKind::Avoid })))
    }
}
