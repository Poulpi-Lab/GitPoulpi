//! What the Update panel says and offers, as plain data (no window): the buttons for a snapshot of the
//! shared update state, the body rows, and the key of each button. The terminal UI's panel draws the same
//! rows; the facts come from `gitpoulpi_link::updates`.

use gitpoulpi_config::UpdateMode;
use gitpoulpi_i18n::msg::security_notice as security_msg;
use gitpoulpi_i18n::msg::updates as msg;
use gitpoulpi_link::updates::auto::Phase;
use gitpoulpi_link::updates::{commands, plans, Snapshot, UpdatesCommand, RUNNING};
use gitpoulpi_update::plan::{
    display_command, AnnounceReason, Elevation, NothingReason, Procedure,
};

/// A button of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Update and restart (a swap), or run the package manager.
    Primary,
    Copy,
    Terminal,
    Revert,
    /// The release page in the browser.
    Download,
    Notes,
    Skip,
    Check,
    /// The security notice's page in the browser.
    Notice,
    Close,
}

impl Act {
    /// The key that presses the button (the panel's hint line lists them).
    pub fn key(self) -> &'static str {
        match self {
            Act::Primary => "u",
            Act::Copy => "c",
            Act::Terminal => "t",
            Act::Revert => "v",
            Act::Download => "d",
            Act::Notes => "n",
            Act::Skip => "s",
            Act::Notice => "a",
            Act::Check => "r",
            Act::Close => "q",
        }
    }

    /// The palette command the button is the twin of; the main button has none (it updates and restarts).
    pub fn command(self) -> Option<UpdatesCommand> {
        Some(match self {
            Act::Primary | Act::Close => return None,
            Act::Copy => UpdatesCommand::CopyCommand,
            Act::Terminal => UpdatesCommand::RunInTerminal,
            Act::Revert => UpdatesCommand::Revert,
            Act::Download => UpdatesCommand::Download,
            Act::Notes => UpdatesCommand::ReleaseNotes,
            Act::Skip => UpdatesCommand::Skip,
            Act::Notice => UpdatesCommand::SecurityNotice,
            Act::Check => UpdatesCommand::CheckNow,
        })
    }
}

/// The act a key letter stands for (`Enter` is the main button too).
pub fn act_of_key(key: &str) -> Option<Act> {
    Some(match key {
        "enter" | "u" => Act::Primary,
        "c" => Act::Copy,
        "t" => Act::Terminal,
        "v" => Act::Revert,
        "d" => Act::Download,
        "n" => Act::Notes,
        "s" => Act::Skip,
        "a" => Act::Notice,
        "r" => Act::Check,
        "escape" | "q" => Act::Close,
        _ => return None,
    })
}

/// The buttons for `snap`, main one first: `(action, label)`.
pub fn actions(snap: &Snapshot) -> Vec<(Act, String)> {
    let install = &snap.install;
    let known = snap.available.is_some() || snap.skipped.is_some();
    let off = snap.mode == UpdateMode::Off;
    let busy = matches!(install.phase, Phase::Downloading(_) | Phase::Installing(_));
    let mut out: Vec<(Act, String)> = Vec::new();
    match &install.procedure {
        Procedure::Swap { .. } if install.updatable && !off && !busy => {
            if known || matches!(install.phase, Phase::Ready(_)) {
                out.push((Act::Primary, msg::BTN_UPDATE_RESTART.get().to_string()));
            }
        }
        Procedure::Run { .. } if known && !off && !busy => {
            out.push((Act::Primary, msg::BTN_RUN_UPDATE.get().to_string()));
        }
        _ => {}
    }
    if known && !off {
        match &install.procedure {
            Procedure::Show { commands } if !commands.is_empty() => {
                out.push((Act::Copy, msg::BTN_COPY.get().to_string()));
                out.push((Act::Terminal, msg::BTN_TERMINAL.get().to_string()));
            }
            Procedure::Run { .. } => out.push((Act::Copy, msg::BTN_COPY.get().to_string())),
            Procedure::Announce { commands, .. } if !commands.is_empty() => {
                out.push((Act::Copy, msg::BTN_COPY.get().to_string()));
            }
            _ => {}
        }
    }
    if let Some(previous) = &install.revert_to {
        if !busy {
            out.push((Act::Revert, msg::btn_revert(previous)));
        }
    }
    if known
        && !off
        && !matches!(
            install.procedure,
            Procedure::Swap { .. } | Procedure::Run { .. }
        )
    {
        out.push((Act::Download, msg::BTN_DOWNLOAD.get().to_string()));
    }
    if snap.advisories.iter().any(|a| a.safe_url().is_some()) {
        out.push((Act::Notice, security_msg::BTN_OPEN.get().to_string()));
    }
    out.push((Act::Notes, msg::BTN_NOTES.get().to_string()));
    if snap.available.is_some() && !off {
        out.push((Act::Skip, msg::BTN_SKIP.get().to_string()));
    }
    if !off {
        out.push((Act::Check, msg::BTN_CHECK.get().to_string()));
    }
    out.push((Act::Close, msg::BTN_CLOSE.get().to_string()));
    out
}

/// How a body row looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Plain,
    Muted,
    Heading,
    Accent,
    Danger,
    Command,
}

/// One paragraph of the body; `indent` is in steps of one level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub text: String,
    pub look: Look,
    pub indent: u8,
}

fn row(text: impl Into<String>, look: Look, indent: u8) -> Row {
    Row {
        text: text.into(),
        look,
        indent,
    }
}

/// The running build: `v0.1.0`, and `v0.1.0 (abc1234)` for a development build, as the terminal UI's
/// `running_label` (the short hash from `build.rs`).
pub fn running_label() -> String {
    match option_env!("GITPOULPI_GIT_HASH").filter(|h| !h.is_empty()) {
        Some(hash) => format!("v{RUNNING} ({hash})"),
        None => format!("v{RUNNING}"),
    }
}

/// Where the update stands, as one line and its look.
pub fn status(snap: &Snapshot, progress: Option<(u64, Option<u64>)>) -> (String, Look) {
    let install = &snap.install;
    match &install.phase {
        Phase::Downloading(version) => (
            match progress {
                Some((done, Some(total))) if total > 0 => {
                    msg::head_downloading(version, done * 100 / total)
                }
                _ => msg::head_downloading_unknown(version),
            },
            Look::Accent,
        ),
        Phase::Installing(version) => (msg::head_installing(version), Look::Accent),
        Phase::Ready(version) => (msg::head_ready(version), Look::Accent),
        Phase::Failed(reason) => (msg::head_failed(reason), Look::Danger),
        Phase::Idle => {
            if snap.mode == UpdateMode::Off {
                (msg::HEAD_OFF.get().to_string(), Look::Muted)
            } else if snap.checking {
                (msg::HEAD_CHECKING.get().to_string(), Look::Muted)
            } else if let Some(r) = &snap.available {
                (msg::head_available(&r.version), Look::Accent)
            } else if let Some(r) = &snap.skipped {
                (msg::head_skipped(&r.version), Look::Plain)
            } else {
                (msg::head_current(RUNNING), Look::Plain)
            }
        }
    }
}

fn announce_text(reason: AnnounceReason) -> &'static str {
    match reason {
        AnnounceReason::PolicyBlocksSelfUpdate => msg::ANNOUNCE_POLICY.get(),
        AnnounceReason::Managed => msg::ANNOUNCE_MANAGED.get(),
        AnnounceReason::Container => msg::ANNOUNCE_CONTAINER.get(),
        AnnounceReason::LegacyReadOnly => msg::ANNOUNCE_LEGACY_READ_ONLY.get(),
        AnnounceReason::AptWithoutRepository => msg::ANNOUNCE_APT.get(),
        AnnounceReason::NoRevert => msg::ANNOUNCE_NO_REVERT.get(),
    }
}

/// The severity word of a notice.
fn severity_word(severity: &str) -> String {
    match severity.trim().to_ascii_lowercase().as_str() {
        "critical" => security_msg::SEV_CRITICAL.get().to_string(),
        "high" => security_msg::SEV_HIGH.get().to_string(),
        "medium" => security_msg::SEV_MEDIUM.get().to_string(),
        "low" => security_msg::SEV_LOW.get().to_string(),
        other => other.to_string(),
    }
}

/// The security notices that name this build: a red heading, then per notice the severity and summary,
/// the fixed version and the link. A package-managed install is told to update with its package manager.
fn push_advisories(rows: &mut Vec<Row>, snap: &Snapshot) {
    if snap.advisories.is_empty() {
        return;
    }
    rows.push(row("", Look::Plain, 0));
    rows.push(row(security_msg::PANEL_HEADING.get(), Look::Danger, 0));
    for advisory in &snap.advisories {
        rows.push(row(
            security_msg::advisory_line(severity_word(&advisory.severity), &advisory.summary),
            Look::Plain,
            1,
        ));
        let fixed = match advisory
            .fixed
            .as_deref()
            .map(str::trim)
            .filter(|f| !f.is_empty())
        {
            Some(version) => security_msg::fixed_in(version),
            None => security_msg::NO_FIX.get().to_string(),
        };
        rows.push(row(fixed, Look::Muted, 2));
        if let Some(url) = advisory.safe_url() {
            rows.push(row(security_msg::link_line(url), Look::Command, 2));
        }
    }
    if !matches!(snap.install.procedure, Procedure::Swap { .. }) {
        rows.push(row(security_msg::PACKAGE_MANAGER.get(), Look::Plain, 1));
    }
}

/// The body for `snap`.
pub fn content(snap: &Snapshot, progress: Option<(u64, Option<u64>)>) -> Vec<Row> {
    let install = &snap.install;
    let known = snap.available.is_some() || snap.skipped.is_some();
    let mut rows = vec![row(msg::panel_version(running_label()), Look::Heading, 0)];
    let via = match install.channel {
        Some(channel) => msg::panel_installed_with(plans::channel_label(channel)),
        None => msg::PANEL_DETECTING.get().to_string(),
    };
    rows.push(row(via, Look::Muted, 0));
    rows.push(row("", Look::Plain, 0));
    let (line, look) = status(snap, progress);
    rows.push(row(line, look, 0));
    if let Some(message) = &install.message {
        rows.push(row("", Look::Plain, 0));
        rows.push(row(msg::panel_admin_message(message), Look::Plain, 0));
    }
    push_advisories(&mut rows, snap);
    let off = snap.mode == UpdateMode::Off;
    let list = |rows: &mut Vec<Row>, list: &[String]| {
        for command in list {
            rows.push(row(command.clone(), Look::Command, 1));
        }
    };
    match &install.procedure {
        Procedure::Nothing(NothingReason::NoInstallRecord) => {
            rows.push(row("", Look::Plain, 0));
            rows.push(row(msg::PANEL_NO_RECORD.get(), Look::Muted, 0));
        }
        Procedure::Nothing(NothingReason::ModeOff) => {}
        _ if off => {}
        Procedure::Swap { elevation, .. } => {
            if known || matches!(install.phase, Phase::Ready(_)) {
                rows.push(row("", Look::Plain, 0));
                let note = if cfg!(windows) {
                    msg::PANEL_NOTE_SWAP_WINDOWS.get()
                } else {
                    msg::PANEL_NOTE_SWAP.get()
                };
                rows.push(row(note, Look::Plain, 0));
                if *elevation == Elevation::Uac {
                    rows.push(row(msg::PANEL_NOTE_UAC.get(), Look::Muted, 0));
                }
            }
        }
        Procedure::Run { argv, elevation } => {
            if known {
                rows.push(row("", Look::Plain, 0));
                let note = if cfg!(windows) {
                    msg::PANEL_NOTE_RUN_WINDOWS.get()
                } else {
                    msg::PANEL_NOTE_RUN.get()
                };
                rows.push(row(note, Look::Plain, 0));
                rows.push(row(msg::PANEL_RUN_COMMAND.get(), Look::Muted, 0));
                list(&mut rows, &[display_command(argv)]);
                if *elevation == Elevation::Uac {
                    rows.push(row(msg::PANEL_NOTE_UAC.get(), Look::Muted, 0));
                }
            }
        }
        Procedure::Show { commands } => {
            if known {
                rows.push(row("", Look::Plain, 0));
                rows.push(row(msg::PANEL_SHOW_INTRO.get(), Look::Plain, 0));
                list(&mut rows, commands);
            }
        }
        Procedure::Announce {
            reason, commands, ..
        } => {
            rows.push(row("", Look::Plain, 0));
            rows.push(row(announce_text(*reason), Look::Plain, 0));
            if known {
                list(&mut rows, commands);
            }
        }
    }
    rows
}

/// The commands the panel's Copy puts on the clipboard, one per line (empty: nothing to copy).
pub fn copy_text(snap: &Snapshot) -> String {
    commands(&snap.install.procedure).join("\n")
}

/// The command line `Open in terminal` runs: only for a `Show` procedure.
pub fn terminal_command(snap: &Snapshot) -> Option<String> {
    match &snap.install.procedure {
        Procedure::Show { commands } if !commands.is_empty() => Some(commands.join(" && ")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The panel's first line names a development build's commit, as the terminal UI's and the title
    /// bar's version chip. Falsified: the bare version (red in a checkout build).
    #[test]
    fn a_development_build_names_its_commit_on_the_first_line() {
        let label = running_label();
        match option_env!("GITPOULPI_GIT_HASH").filter(|h| !h.is_empty()) {
            Some(hash) => assert_eq!(label, format!("v{RUNNING} ({hash})")),
            None => assert_eq!(label, format!("v{RUNNING}")),
        }
    }

    #[test]
    fn every_button_is_reached_by_its_own_key_and_the_keys_are_distinct() {
        let all = [
            Act::Primary,
            Act::Copy,
            Act::Terminal,
            Act::Revert,
            Act::Download,
            Act::Notes,
            Act::Skip,
            Act::Check,
            Act::Notice,
            Act::Close,
        ];
        let mut seen = std::collections::BTreeSet::new();
        for act in all {
            assert!(seen.insert(act.key()), "{act:?} shares its key");
            assert_eq!(act_of_key(act.key()), Some(act), "{act:?}");
        }
        assert_eq!(act_of_key("enter"), Some(Act::Primary));
        assert_eq!(act_of_key("escape"), Some(Act::Close));
        assert_eq!(act_of_key("x"), None);
    }

    #[test]
    fn a_button_that_is_not_the_main_one_has_a_palette_twin() {
        for act in [
            Act::Copy,
            Act::Terminal,
            Act::Revert,
            Act::Download,
            Act::Notes,
            Act::Skip,
            Act::Check,
            Act::Notice,
        ] {
            assert!(act.command().is_some(), "{act:?}");
        }
        assert_eq!(act_of_key("u").and_then(Act::command), None);
    }
}
