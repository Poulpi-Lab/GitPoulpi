//! The workspace search's neutral half: which repositories a search covers
//! ([`scope`]) and how the answers of every repository merge into one grouped
//! list a frontend paints ([`model`]). The popup is the frontend's; the debounced
//! `Search` fan-out, the generation and the partial-answer retries are
//! [`controller`].

pub mod controller;
pub mod model;
pub mod scope;
pub use controller::WorkspaceSearch;
