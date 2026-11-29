//! The history-rewrite workbench's analysis tabs, frontend-neutral: the rows
//! each tab lists, which of them are ticked, where the cursor is, and what a
//! tab's action adds to the recipe.
//!
//! - [`secrets`]: the Secrets tab (scan findings, "Remove from history").
//! - [`identities`]: the Identities tab (names and emails, "Merge into...",
//!   the `.mailmap` offer).
//! - [`size`]: the Size tab (largest files, folders, deleted files, the two
//!   removal rules).
//!
//! The requests these tabs make and the runs that wait for their answers are
//! in `gitpoulpi_link::rewrite_analysis`; a frontend draws the rows its own
//! way and passes the recipe's rules in when an action adds to them.

pub mod identities;
pub mod secrets;
pub mod size;
