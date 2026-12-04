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
                    gitpoulpi_testkit::contract::$name(&backend);
                }
            )+
        }
    };
}

gitpoulpi_testkit::for_each_contract_check!(contract_tests);

#[cfg(feature = "lfs")]
mod lfs_checks {
    use super::backend;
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
