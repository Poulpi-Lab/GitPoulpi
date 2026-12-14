//! Git in WSL (Windows only): what the Settings and the errors say about it.
//!
//! The runner itself lives in `gitpoulpi-cli-backend` (`wsl` module); this is
//! the plain data every frontend shows: whether the kind can be used, and
//! why not.

use serde::{Deserialize, Serialize};

/// The oldest git the project supports (`docs/developer/testing.md`), also
/// what git in a WSL distribution must reach.
pub const GIT_MIN_VERSION: (u32, u32) = (2, 34);

/// Why git in WSL cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WslUnavailableReason {
    /// Not running on Windows: WSL does not exist here.
    NotWindows,
    /// `wsl.exe` is missing or the Windows Subsystem for Linux is not
    /// installed (or not finished installing: it needs a restart).
    NotInstalled,
    /// WSL is installed but holds no Linux distribution.
    NoDistribution,
    /// The distribution named in `git_backend.wsl_distro` does not exist.
    DistributionMissing { name: String },
    /// The distribution has no `git`.
    GitMissing { distro: String },
    /// The distribution's git is older than [`GIT_MIN_VERSION`].
    GitTooOld { distro: String, version: String },
    /// This build of GitPoulpi carries no WSL helper (it was built without
    /// the Linux target).
    HelperNotBuilt,
    /// A path the distribution cannot reach (a repository inside another
    /// distribution, a network share WSL does not mount).
    PathUnreachable { path: String },
    /// WSL started but the helper did not answer, or stopped and could not
    /// be restarted.
    Broken { detail: String },
}

impl WslUnavailableReason {
    /// The English message (CLI, MCP and logs; the terminal UI has its own
    /// translated text).
    pub fn message(&self) -> String {
        let (major, minor) = GIT_MIN_VERSION;
        match self {
            Self::NotWindows => "Git in WSL is only available on Windows.".into(),
            Self::NotInstalled => "The Windows Subsystem for Linux is not installed (or needs a \
                 restart to finish installing). Install it with `wsl --install`."
                .into(),
            Self::NoDistribution => "WSL has no Linux distribution. Install one with \
                 `wsl --install -d Ubuntu`."
                .into(),
            Self::DistributionMissing { name } => format!(
                "The WSL distribution \"{name}\" does not exist (git_backend.wsl_distro). \
                 `wsl --list` shows the installed ones."
            ),
            Self::GitMissing { distro } => format!(
                "git is not installed in the WSL distribution \"{distro}\". Install it there \
                 (for example `sudo apt install git`)."
            ),
            Self::GitTooOld { distro, version } => format!(
                "git {version} in the WSL distribution \"{distro}\" is too old; GitPoulpi needs \
                 {major}.{minor} or newer."
            ),
            Self::HelperNotBuilt => "This build of GitPoulpi does not include the WSL helper \
                 (it was built without the x86_64-unknown-linux-musl target)."
                .into(),
            Self::PathUnreachable { path } => format!(
                "Git in WSL cannot reach {path}: only Windows drives and the chosen \
                 distribution's own files are reachable."
            ),
            Self::Broken { detail } => format!("Git in WSL stopped answering: {detail}"),
        }
    }
}

/// What a check of git in WSL found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WslStatus {
    /// Usable: the distribution and its git version (`2.43.0`).
    Ready {
        distro: String,
        git_version: String,
    },
    /// The distribution is there (`wsl.exe --list`), its git not checked
    /// yet: running anything in a distribution starts the WSL virtual
    /// machine (and with WSLg a window that takes the keyboard focus), so
    /// git's version is checked by the first git command run there, never
    /// by a check of its own.
    Found {
        distro: String,
    },
    Unavailable(WslUnavailableReason),
}

impl WslStatus {
    pub fn is_ready(&self) -> bool {
        matches!(self, WslStatus::Ready { .. })
    }

    /// Whether it can be chosen: ready, or a distribution found whose git
    /// is not checked yet.
    pub fn is_usable(&self) -> bool {
        !matches!(self, WslStatus::Unavailable(_))
    }

    /// The reason it cannot be used, `None` when it can.
    pub fn reason(&self) -> Option<&WslUnavailableReason> {
        match self {
            WslStatus::Ready { .. } | WslStatus::Found { .. } => None,
            WslStatus::Unavailable(reason) => Some(reason),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reason_has_a_message_naming_what_to_do() {
        let reasons = [
            WslUnavailableReason::NotWindows,
            WslUnavailableReason::NotInstalled,
            WslUnavailableReason::NoDistribution,
            WslUnavailableReason::DistributionMissing { name: "Deb".into() },
            WslUnavailableReason::GitMissing {
                distro: "Ubuntu".into(),
            },
            WslUnavailableReason::GitTooOld {
                distro: "Ubuntu".into(),
                version: "2.17.1".into(),
            },
            WslUnavailableReason::HelperNotBuilt,
            WslUnavailableReason::PathUnreachable {
                path: r"\\server\share".into(),
            },
            WslUnavailableReason::Broken {
                detail: "exit 1".into(),
            },
        ];
        for reason in reasons {
            let text = reason.message();
            assert!(!text.is_empty());
            assert!(!text.contains('\u{2014}'), "no em dash: {text}");
        }
        assert!(WslUnavailableReason::GitTooOld {
            distro: "U".into(),
            version: "2.17.1".into()
        }
        .message()
        .contains("2.34"));
    }

    #[test]
    fn a_status_says_whether_it_is_ready() {
        let ready = WslStatus::Ready {
            distro: "Ubuntu".into(),
            git_version: "2.43.0".into(),
        };
        assert!(ready.is_ready());
        assert_eq!(ready.reason(), None);
        let missing = WslStatus::Unavailable(WslUnavailableReason::NotInstalled);
        assert!(!missing.is_ready());
        assert_eq!(missing.reason(), Some(&WslUnavailableReason::NotInstalled));
        assert!(!missing.is_usable());
        let found = WslStatus::Found {
            distro: "Ubuntu".into(),
        };
        assert!(!found.is_ready() && found.is_usable());
        assert_eq!(found.reason(), None);
    }
}
