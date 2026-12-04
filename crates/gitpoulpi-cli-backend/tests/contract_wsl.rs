//! The shared contract suite against `SystemGitBackend` running every git
//! command through the WSL runner (`gitpoulpi_cli_backend::wsl`).
//!
//! - **Linux and macOS**: the real helper loop runs on a thread of the test
//!   process over pipes (`WslRunner::in_process`), with no path translation:
//!   this proves the runner seam, the protocol and the helper carry every
//!   operation exactly like local processes do.
//! - **Windows**: real git in WSL, only when `GITPOULPI_TEST_WSL` is set (to
//!   a distribution name, or `default` for WSL's default one), so a machine
//!   without WSL still passes the gate. The fixtures live in the Windows temp
//!   directory, so this also covers the path translation.
//!
//! One runner for the whole binary: every check's git processes share one
//! helper, so this also runs many processes at once over one pipe.

use std::sync::{Arc, OnceLock};

use gitpoulpi_cli_backend::runner::GitRunner;
use gitpoulpi_cli_backend::wsl::WslRunner;
use gitpoulpi_cli_backend::SystemGitBackend;

fn runner() -> Option<Arc<WslRunner>> {
    static RUNNER: OnceLock<Option<Arc<WslRunner>>> = OnceLock::new();
    RUNNER
        .get_or_init(|| {
            #[cfg(unix)]
            {
                Some(Arc::new(WslRunner::in_process()))
            }
            #[cfg(not(unix))]
            {
                let distro = std::env::var("GITPOULPI_TEST_WSL").ok()?;
                // The fixtures' git runs with the testkit's global config and
                // no system config (no `core.autocrlf`, `file` transport
                // allowed): git in WSL gets the same, through the helper
                // `wsl.exe` starts (`WSLENV` carries the variables, the
                // path translated).
                gitpoulpi_testkit::allow_file_submodules();
                let wslenv = std::env::var("WSLENV").unwrap_or_default();
                let wslenv = [wslenv.as_str(), "GIT_CONFIG_GLOBAL/p:GIT_CONFIG_NOSYSTEM"]
                    .iter()
                    .filter(|s| !s.is_empty())
                    .copied()
                    .collect::<Vec<_>>()
                    .join(":");
                std::env::set_var("WSLENV", wslenv);
                let distro = if distro == "default" {
                    String::new()
                } else {
                    distro
                };
                let runner = WslRunner::new(&distro);
                if let Err(e) = runner.ready() {
                    panic!("GITPOULPI_TEST_WSL is set but git in WSL is not usable: {e}");
                }
                Some(Arc::new(runner))
            }
        })
        .clone()
}

/// The backend over the shared runner, `None` when the suite is skipped.
fn backend() -> Option<SystemGitBackend> {
    let runner: Arc<dyn GitRunner> = runner()?;
    Some(SystemGitBackend::with_runner(runner))
}

/// Why a check cannot hold when the fixtures are made by Git for Windows and
/// the backend is git in WSL (`None`: it runs). Each is a limitation of
/// sharing one repository between the two sides, written down in
/// `docs/user/config-reference.md` ("Git in WSL"), not of the runner.
fn cross_side(check: &str) -> Option<&'static str> {
    if cfg!(unix) {
        return None;
    }
    let old_git = runner()
        .and_then(|r| r.git_version())
        .is_some_and(|v| v < (2, 45));
    match check {
        "check_reflog_and_lost_commits_in_a_reftable_repository" if old_git => {
            Some("git in WSL is older than 2.45 and cannot read a reftable repository")
        }
        "check_discover_recognises_a_linked_worktree"
        | "check_rewrite_moves_a_branch_checked_out_in_a_linked_worktree" => {
            Some("a worktree Git for Windows made records Windows paths git in WSL cannot follow")
        }
        "check_a_canceled_fetch_kills_the_helpers_git_started" => {
            Some("the fixture's upload-pack command writes to Windows paths a Linux shell cannot")
        }
        "check_rewrite_extract_as_a_submodule_adds_one_commit_and_undoes" => {
            Some("git in WSL writes the new submodule's URL as a Linux path")
        }
        "check_a_helpers_credential_reaches_the_remote_and_the_repositorys_own_helpers_do_not_run"
        | "check_no_network_auth_entry_means_unchanged_behaviour" => {
            Some("the fixture's credential helpers leave their marker at a Windows path")
        }
        "check_clone_of_an_lfs_repo_has_real_content" => {
            Some("the fixture's committed .lfsconfig names the LFS store by a Windows path")
        }
        "check_split_signs_when_asked" => {
            Some("ssh refuses a key file on a Windows drive (its permissions look too open)")
        }
        _ => None,
    }
}

macro_rules! contract_tests {
    ($($name:ident),+ $(,)?) => {
        mod wsl_runner {
            $(
                #[test]
                fn $name() {
                    let Some(backend) = super::backend() else {
                        eprintln!("skipped: set GITPOULPI_TEST_WSL to run against git in WSL");
                        return;
                    };
                    if let Some(why) = super::cross_side(stringify!($name)) {
                        eprintln!("skipped: {why}");
                        return;
                    }
                    gitpoulpi_testkit::contract::$name(&backend);
                }
            )+
        }
    };
}

gitpoulpi_testkit::for_each_contract_check!(contract_tests);

#[cfg(feature = "lfs")]
mod lfs_checks {
    use super::{backend, cross_side};
    gitpoulpi_testkit::for_each_lfs_check!(contract_tests);
}

#[test]
fn the_backend_names_its_runner() {
    use gitpoulpi_core::GitBackend;
    if let Some(backend) = backend() {
        assert_eq!(backend.name(), "wsl");
    }
    assert_eq!(SystemGitBackend::new().name(), "system");
}
