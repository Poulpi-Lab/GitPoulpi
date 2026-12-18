//! The commit graph's frontend-neutral model: lane assignment ([`layout`]),
//! the cell vocabulary it produces ([`part`]), stash rows and the Log's row
//! arithmetic ([`stash`]), lazy history paging ([`paging`]) and the load
//! settings ([`load`]).
//!
//! Nothing here knows how a cell is drawn or what a colour is: the layout
//! hands out [`ColorRef`]s and each frontend resolves them against its own
//! palette and theme.

pub mod ghost_ref;
pub mod layout;
pub mod load;
pub mod paging;
pub mod part;
pub mod shown;
pub mod solo;
pub mod stash;
pub mod total;
pub mod walk_filter;

pub use layout::{
    build_graph_grid_themed, GraphGrid, GraphRow, GraphTail, LaneLayout, Relaid, WipAnchor,
};
pub use load::LogLoadSettings;
pub use paging::{lookahead_rows, LazyLog, LogPageRequest};
pub use part::{ColorRef, NodeKind, Sides, TreeCell, TreePart};
pub use shown::{ref_connector_applies, stash_rows_shown};
pub use solo::{solo_filter_nodes, solo_target_oid};
pub use stash::{place_stashes, GraphStash, LogEntry, LogRows, StashSlot};
pub use total::{refs_key, CommitTotal, TotalShown};
pub use walk_filter::{load_walk_filter, walk_filter};

#[cfg(test)]
mod incremental_tests;
#[cfg(test)]
mod tests;
