//! Per-request traces for the Activity Log's git timings
//! (`log.git_timings`).
//!
//! A client that wants to know how a request was answered adds [`ARG`] to
//! its `args`; the daemon takes the key out before dispatching (so no
//! operation and no cache key ever sees it) and answers with
//! [`Response::trace`](crate::Response::trace): which backend ran it, how
//! long the work ran in the daemon and which `git` processes it started,
//! each with its duration (none: in process, libgit2 for that backend, or
//! the daemon's read cache). Off by default; a request without the key is
//! answered exactly as before, and a daemon from before this existed ignores
//! the key.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The `args` key asking for a trace.
pub const ARG: &str = "_trace";

/// How a request was answered.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadTrace {
    /// Time spent in the daemon on the work itself, microseconds (the lock
    /// wait and the IPC are not in it).
    pub ran_us: u64,
    /// The daemon's backend (`GitBackend::name`: `git2`, `system`, or a
    /// later kind).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub backend: String,
    /// The processes the work started, in order: empty when it ran in
    /// process or came from the read cache.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calls: Vec<GitCall>,
    /// Answered from the daemon's read cache, nothing computed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cached: bool,
    /// A `Log` answered from the Log the daemon held (the targeted refresh):
    /// `Some(0)` unchanged, `Some(n)` with `n` new commits put in front.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub targeted: Option<u32>,
}

/// One process a traced request started.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitCall {
    /// What ran it: `system git` (the git program) or `wsl` (git in WSL).
    pub kind: String,
    /// The arguments after `git`, joined by spaces (cut when long).
    pub args: String,
    /// From its start to the next process's start, or to the end of the
    /// work for the last one, microseconds (so it includes reading the
    /// output).
    pub us: u64,
}

impl ReadTrace {
    /// The part of the work that was not one of [`Self::calls`]: in process.
    pub fn in_process_us(&self) -> u64 {
        let calls: u64 = self.calls.iter().map(|c| c.us).sum();
        self.ran_us.saturating_sub(calls)
    }
}

/// `args` with the key added (a non-object is left alone).
pub fn with_trace(mut args: Value) -> Value {
    if let Some(map) = args.as_object_mut() {
        map.insert(ARG.into(), Value::Bool(true));
    }
    args
}

/// Removes the key from `args`; whether it asked for a trace.
pub fn take(args: &mut Value) -> bool {
    args.as_object_mut()
        .and_then(|map| map.remove(ARG))
        .is_some_and(|v| v.as_bool() == Some(true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_is_taken_out_of_the_args() {
        let mut args = with_trace(serde_json::json!({ "opts": 1 }));
        assert!(take(&mut args));
        assert_eq!(args, serde_json::json!({ "opts": 1 }));
        assert!(!take(&mut args), "asked once");
    }

    #[test]
    fn an_empty_trace_is_small_on_the_wire() {
        let json = serde_json::to_string(&ReadTrace::default()).unwrap();
        assert_eq!(json, r#"{"ran_us":0}"#);
    }
}
