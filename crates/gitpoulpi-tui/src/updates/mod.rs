//! Knowing when a newer GitPoulpi exists and what to do about it (the
//! updates-and-install and install-channels designs): the title bar's version
//! chip, the update panel, the Release notes tab and the check behind them.
//!
//! The state machine, the check, the install (`auto`), the updater handoff
//! and the terminal launch live in `gitpoulpi_link::updates`, shared with the
//! desktop frontend; this module re-exports them and keeps what draws:
//!
//! - [`chip`]: the version chip in the title bar; a click opens the panel.
//! - [`panel`]: the update panel (version, "Installed with", the actions of
//!   the install channel's procedure).
//! - [`notes`]: the Release notes tab (a view of the Home window).
//! - [`plans`]: what this install is and what may be done about an update.
//! - [`auto`]: download and stage; [`handoff`]: the job for
//!   `gitpoulpi-updater`; [`terminal`]: "Open in terminal".
//!
//! The check runs on a thread of its own, a couple of seconds after startup
//! has settled, never on the render thread, and only when the cache file says
//! a day has passed (`updates.json` in the data folder keeps the last answer,
//! when it was asked and the version the user skipped). A failed background
//! check is silent: one line in the application log. A check the user asked
//! for (palette) says so on the status line. `auto` mode downloads and stages
//! the release by itself when this build came from a release archive;
//! otherwise it behaves like `notify`.

#[allow(unused_imports)]
pub(crate) use gitpoulpi_link::updates::*;

pub(crate) mod chip;
pub(crate) mod notes;
pub(crate) mod panel;

#[allow(unused_imports)]
use std::path::{Path, PathBuf};

#[allow(unused_imports)]
use gitpoulpi_config::{UpdateChannel, UpdateMode};
#[allow(unused_imports)]
use gitpoulpi_hosting::updates::sources::SourceSpec;
#[allow(unused_imports)]
use gitpoulpi_hosting::updates::{Release, UpdateState};
#[allow(unused_imports)]
use gitpoulpi_i18n::msg::security_notice as security_msg;
#[allow(unused_imports)]
use gitpoulpi_i18n::msg::updates as msg;

/// The short git hash of a development build (`build.rs`; empty for a
/// release archive and when git was not there).
pub(crate) const GIT_HASH: &str = match option_env!("GITPOULPI_GIT_HASH") {
    Some(hash) => hash,
    None => "",
};

/// The terminal's side of the state machine: repaints through the redraw
/// poke (the trait's default) and lists the downloads in the jobs panel.
struct TuiHost;

impl host::UpdatesHost for TuiHost {
    fn job_started(&self, label: String, cancel: host::LocalCancel) -> u64 {
        crate::jobs_ui::local_start(label, cancel)
    }

    fn job_relabeled(&self, id: u64, label: String) {
        crate::jobs_ui::local_relabel(id, label);
    }

    fn job_finished(&self, id: u64, state: gitpoulpi_ipc::JobState) {
        crate::jobs_ui::local_finish(id, state);
    }
}

/// Publishes `updates.mode` / `updates.channel` / `updates.repo` (see
/// `gitpoulpi_link::updates::configure`) after plugging the terminal's host in.
pub(crate) fn configure(config: &gitpoulpi_config::Config, state_path: Option<PathBuf>) {
    host::install(std::sync::Arc::new(TuiHost));
    // Tests inject their own facts (`auto::set_updatable`).
    #[cfg(test)]
    disable_background_reads();
    gitpoulpi_link::updates::configure(config, state_path);
}

/// Runs the palette's update actions: the shared ones, then the views.
pub(crate) fn run(command: UpdatesCommand) -> Option<String> {
    match command {
        UpdatesCommand::ShowPanel => {
            panel::open();
            None
        }
        UpdatesCommand::CopyCommand => panel::copy_command(),
        UpdatesCommand::RunInTerminal => panel::run_in_terminal(),
        other => run_headless(other),
    }
}

/// The chip's text for the running build: `v0.1.0`, and for a development
/// build `v0.1.0 (abc1234)`.
pub(crate) fn running_label() -> String {
    if GIT_HASH.is_empty() {
        format!("v{RUNNING}")
    } else {
        format!("v{RUNNING} ({GIT_HASH})")
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod auto_tests;
