//! Placement of lettering in a comic panel.
//!
//! All positions are in page pixels. Variant geometry is local to
//! an origin. Applying that translation once gives its page geometry.
//! Store a panel with its anchors and other art, then borrow a scene
//! to plan any number of balloons against the same panel.
mod clip;
mod origins;
mod scene;

pub use origins::{OriginBuilder, OriginSpec, Position};
pub use scene::{Anchor, ArtKind, ForeignArt, ForeignBox, Obstacle, PanelArea, Scene, Zone};
