//! What the decoration of a page template is placed against: the sheet and
//! the frames as they were laid. It is kept with the page, so that its
//! furniture can be set again without the paginator.
use crate::{BlockId, Color, Rect, Transform, composed::Template};
use std::{collections::BTreeMap, sync::Arc};

/// A picture of a frame: its resource, and the transform from the fractions
/// of the picture to the sheet.
pub type Pictured = (Arc<str>, Transform);

/// A frame or a module of the sheet, by its name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    pub rect: Rect,
    /// The box that the template gives it, before its content moves it.
    pub declared: Rect,
    /// It takes no room here, so nothing hangs from it.
    pub collapsed: bool,
    /// No connector reaches it: it takes no room, or it may be empty and is.
    pub absent: bool,
}

/// Both halves of a spread share one. Every rectangle is on the whole
/// sheet, from the trim of the page on its left.
#[derive(Clone, Debug)]
pub(crate) struct Backdrop {
    /// The template with the modules of this page in it.
    pub template: Arc<Template>,
    /// Trim, bleed and type area of the two pages of a spread.
    pub spread: Option<[Rect; 3]>,
    /// Distance of each half from the left of the sheet.
    pub offsets: [f64; 2],
    pub places: BTreeMap<Arc<str>, Place>,
    /// Lines to write on in the frames that hold nothing, and the setting
    /// that asks for them.
    pub rules: Box<[(Rect, Color, Arc<str>)]>,
    /// Titles in the order of the frames that hold them.
    pub headings: Box<[(Arc<str>, BlockId)]>,
    /// The pictures of the frames where a connector looks for a point: the
    /// resource, and its place from the fractions of the whole picture.
    pub pictures: BTreeMap<Arc<str>, Box<[Pictured]>>,
}

/// The template of a sheet as it was laid, for the checks that read its
/// frames in the axes of the template.
#[derive(Clone, Debug)]
pub(crate) struct Laid {
    /// The template with the modules of this page in it.
    pub template: Arc<Template>,
    /// Final boxes of its groups.
    pub groups: Box<[(Arc<str>, Rect)]>,
    /// Trim and bleed of the sheet, of both pages when it is a spread.
    pub sheet: [Rect; 2],
    /// From the coordinates of each half to those axes.
    pub maps: [Transform; 2],
}

impl PartialEq for Laid {
    fn eq(&self, other: &Self) -> bool {
        let same =
            Arc::ptr_eq(&self.template, &other.template) || self.template.settings() == other.template.settings();
        same && self.groups == other.groups && self.sheet == other.sheet && self.maps == other.maps
    }
}

impl PartialEq for Backdrop {
    fn eq(&self, other: &Self) -> bool {
        let same =
            Arc::ptr_eq(&self.template, &other.template) || self.template.settings() == other.template.settings();
        same && self.spread == other.spread
            && self.offsets == other.offsets
            && self.places == other.places
            && self.rules == other.rules
            && self.headings == other.headings
            && self.pictures == other.pictures
    }
}

/// An element that is placed by a name, of a frame or of another element.
fn named(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Object(map) => {
            map.get("to").and_then(|to| to.as_str()).is_some_and(|to| to.starts_with('#')) || map.values().any(named)
        }
        serde_json::Value::Array(list) => list.iter().any(named),
        _ => false,
    }
}

impl Backdrop {
    /// The decoration set against this one also stands against `other`, the
    /// same page after an edit of its text.
    pub fn stands(&self, other: &Self) -> bool {
        self.rules == other.rules
            && self.headings == other.headings
            && self.pictures == other.pictures
            && (self.places == other.places || !named(&self.template.settings()["decoration"]["elements"]))
    }

    /// The box of a frame or module, unless the page does not have it.
    pub fn place(&self, name: &str, declared: bool) -> Option<Rect> {
        self.places.get(name).map(|p| if declared { p.declared } else { p.rect })
    }

    /// An element on this name is left out: the box takes no room, or it
    /// belongs to an item or a module that the page does not have.
    pub fn lacks(&self, name: &str) -> bool {
        if let Some(place) = self.places.get(name) {
            return place.collapsed;
        }
        let modules = crate::style::array(&self.template.settings()["modules"]);
        crate::composed::member(name).is_some()
            || modules.iter().any(|m| {
                let holds = |key: &str| crate::style::array(&m[key]).iter().any(|n| n == name);
                m["name"] == name || holds("frames") || holds("groups")
            })
    }
}
