//! Comic source, panel dividers and physical geometry.
//!
//! A split is ordered by reading order, independent of binding direction.
//! Paths are zero-based child indices. An empty path denotes the root list.
//! Ranges are half-open. Split tokens carry both UTF-8 and UTF-16 offsets.
//! Positions inside a script are measured in fence-local UTF-16 code units.
mod edit;
mod grid;
mod parse;
mod polygon;
mod read;
mod script;
mod split;
pub use read::balloon_text;
pub use script::{Kind, Panel, Placement, Properties, Role, Script, Utterance, Writing, parse_point};
pub(crate) type Index = Option<std::sync::Arc<[(usize, Script)]>>;

pub use edit::{merge_cells, move_divider, split_cell};
pub use grid::{Cell, Direction, Divider, Edge, Edges, Geometry, Grid};
pub use polygon::{point_in_polygon, polygon_bounds};
pub use split::{Axis, MIN_PERCENT, Size, Split, SplitIssue, SplitItem, SplitList};
