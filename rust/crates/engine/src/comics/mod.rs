//! Comic source, panel dividers and physical geometry.
//!
//! A split is ordered by reading order, independent of binding direction.
//! Paths are zero-based child indices. An empty path denotes the root list.
//! Ranges are half-open. Split tokens carry both UTF-8 and UTF-16 offsets.
//! Positions inside a script are measured in fence-local UTF-16 code units.
mod art;
mod edit;
mod frames;
mod grid;
pub mod lettering;
mod measure;
mod parse;
mod picture;
mod polygon;
mod read;
mod script;
mod settings;
mod sheet;
mod split;
mod spread;
mod stroke;
mod svg;

pub use art::{ArtBox, Artwork, Fit};
pub use edit::{merge_cells, move_divider, split_cell};
pub use grid::{Cell, Direction, Divider, Edge, Edges, Geometry, Grid};
pub use measure::{Dimension, Shape, Strip, StripPosition, StripWidth, panel_padding, parse_aspect};
pub use picture::{Picture, PictureKind, PlacedPicture};
pub(crate) use polygon::{corners, shared_area};
pub use polygon::{point_in_polygon, polygon_bounds};
pub use read::balloon_text;
pub use script::{Kind, Panel, Placement, Properties, Role, Script, Utterance, Writing, parse_point};
pub use settings::{BorderStyle, FrameLayout, Leaf, PanelStyle, Paper};
pub use sheet::{Letterbox, PanelBox, Sheet};
pub use split::{Axis, MIN_PERCENT, Size, Split, SplitIssue, SplitItem, SplitList};

pub use spread::{Side, Spread, SpreadLayout};

pub use stroke::PanelPaths;
pub use svg::{PanelSvg, SvgImage, SvgTarget};

pub(crate) type Index = Option<std::sync::Arc<[(usize, Script)]>>;
