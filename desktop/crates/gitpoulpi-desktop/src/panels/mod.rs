//! The window's panes. Each one is a GPUI entity that talks to the daemon through `daemon::Backend`
//! and reports to the workspace through events; none of them knows about the others.

pub mod activity;
pub mod board;
pub mod commit_column;
pub mod diff;
pub mod editor;
pub mod file_views;
pub mod home;
pub mod hosting;
pub mod item;
pub mod log;
pub mod merge;
pub mod radar;
pub mod refs;
pub mod review;
pub mod right;
pub mod workspaces;
