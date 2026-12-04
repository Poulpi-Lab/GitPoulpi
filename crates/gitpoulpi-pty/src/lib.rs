//! A child process on an emulated terminal.
//!
//! [`PtySession`] spawns a program on a pty (a ConPTY on Windows, behind
//! the same `portable-pty` API), feeds everything it paints to a `vt100`
//! screen, answers the questions a terminal is expected to answer (see
//! [`answer_queries`]) and lets the caller write keystrokes and read the
//! screen back. It is the implementation behind the AI terminal mode
//! (`gitpoulpi-ai`); the test driver (`xtask::pty`) shares
//! [`answer_queries`], [`RepExpander`] and [`ReplacementKeeper`], the parts that took a Windows CI
//! runner to get right.
//!
//! No `cfg(windows)` in the API: the one place the platforms differ is
//! teardown, documented at [`PtySession::stop`].

mod query;
mod rep;
mod replacement;
mod session;

pub use query::{answer_queries, answer_queries_with, Replies, QUERY_CARRY};
pub use rep::RepExpander;
pub use replacement::{restore as restore_replacement, ReplacementKeeper, STAND_IN};
pub use session::{PtySession, SpawnOptions};
