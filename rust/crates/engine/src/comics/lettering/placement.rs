//! Placement of lettering in a comic panel.
//!
//! All positions are in page pixels. Variant geometry is local to
//! an origin. Applying that translation once gives its page geometry.
//! Store a panel with its anchors and other art, then borrow a scene
//! to plan any number of balloons against the same panel.
mod cache;
mod clip;
mod cost;
mod model;
mod origins;
mod pool;
mod scene;
mod score;
mod search;
mod segments;

pub use model::{Contest, Contour, Level, PanelSide, Pose, Target, Unit, Variant};
pub use origins::{OriginBuilder, OriginSpec, Position};
pub use scene::{Anchor, ArtKind, ForeignArt, ForeignBox, Obstacle, PanelArea, Scene, Zone};
pub use score::{Reason, Score, Term, Terms};
pub use search::{Conflict, Fallback, SearchOptions, Solution};
pub use segments::Connector;
