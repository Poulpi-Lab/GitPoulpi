//! The Integrations page of Settings: the profiles of the code hosts and issue trackers with Connect,
//! Check, Disconnect and Remove, and the Radar options of a connected profile. Tokens only go through
//! the credential helper (`check::Env`), never into a row or a file.

mod actions;
pub mod check;
mod form;
pub mod rows;
pub mod ssh_keys;

pub use actions::IntOp;
pub use check::{install, Env};
pub use rows::Facts;
mod render;
