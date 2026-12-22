//! Comic source, panel dividers and physical geometry.
//!
//! A split is ordered by reading order, independent of binding direction.
//! Paths are zero-based child indices. An empty path denotes the root list.
//! Every range is half-open and uses both UTF-8 bytes and UTF-16 code units.
mod edit;
mod grid;
mod parse;
mod polygon;
mod split;

pub use edit::{merge_cells, move_divider, split_cell};
pub use grid::{Cell, Direction, Divider, Edge, Edges, Geometry, Grid};
pub use polygon::{point_in_polygon, polygon_bounds};
pub use split::{Axis, MIN_PERCENT, Size, Split, SplitIssue, SplitItem, SplitList};
