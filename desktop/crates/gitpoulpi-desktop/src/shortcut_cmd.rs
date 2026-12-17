//! `gitpoulpi-desktop --shortcut install|remove [launcher|desktop|startmenu]`: the window's shortcuts made
//! with no window, for the installers (the Windows setup's "Start menu" and "Desktop" tasks and its
//! uninstaller, `install.sh --product desktop`). The shortcut is exactly the one Settings > Launcher makes
//! (same names, same icon in the installation's desktop colour, same owner tag), so the page shows it as
//! this program's and keeps it up to date.

use gitpoulpi_config::desktop::Place;
use gitpoulpi_config::installation;
use gitpoulpi_link::launcher::{self, Done, Env, Op};

/// What to do, parsed from the two words after `--shortcut`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    pub install: bool,
    pub place: Place,
}

/// Reads `install|remove` and the place (`launcher` when absent: the application menu on Linux, the Start
/// menu on Windows, Applications on macOS).
pub fn parse(op: &str, place: Option<&str>) -> Result<Request, String> {
    let install = match op {
        "install" => true,
        "remove" => false,
        other => return Err(format!("--shortcut takes install or remove, not {other:?}")),
    };
    let place = match place.unwrap_or("launcher") {
        "launcher" => Place::Launcher,
        "desktop" => Place::Desktop,
        "startmenu" => Place::StartMenu,
        other => {
            return Err(format!(
                "unknown shortcut place {other:?} (launcher, desktop or startmenu)"
            ))
        }
    };
    Ok(Request { install, place })
}

/// The exit code and the line to print for `done`: 0 when the shortcut is there (or gone) as asked.
pub fn report(done: &Done) -> (i32, String) {
    match done {
        Done::Installed(p) => (0, format!("shortcut created: {p:?}")),
        Done::Removed(p) => (0, format!("shortcut removed: {p:?}")),
        Done::NothingToRemove(p) => (0, format!("no shortcut to remove: {p:?}")),
        Done::NoTerminal => (1, "no terminal to start from the shortcut".to_string()),
        Done::Failed(e) => (1, format!("shortcut failed: {e}")),
    }
}

/// Runs `request` on this machine for this installation and returns the exit code.
pub fn run(request: Request) -> i32 {
    let store = crate::prefs::PrefsStore::open(
        gitpoulpi_config::ConfigPaths::discover(),
        crate::app::Overrides::default(),
    );
    let eff = installation::effective(store.common(), store.identity());
    let setting = store.common().ui.launch_terminal.clone();
    let env = Env::real(crate::settings::host_page::icon_set)
        .windowed(crate::settings::host_page::window_exe());
    let op = if request.install {
        Op::Install(request.place)
    } else {
        Op::Remove(request.place)
    };
    let (code, line) = report(&launcher::run(&env, &setting, &eff.desktop_logo_color, op));
    if code == 0 {
        println!("{line}");
    } else {
        eprintln!("gitpoulpi-desktop: {line}");
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_after_shortcut_name_the_operation_and_the_place() {
        assert_eq!(
            parse("install", None),
            Ok(Request {
                install: true,
                place: Place::Launcher
            })
        );
        assert_eq!(
            parse("remove", Some("startmenu")),
            Ok(Request {
                install: false,
                place: Place::StartMenu
            })
        );
        assert_eq!(
            parse("install", Some("desktop")).unwrap().place,
            Place::Desktop
        );
        assert!(parse("make", None).is_err());
        assert!(parse("install", Some("dock")).is_err());
    }

    #[test]
    fn a_missing_shortcut_to_remove_is_no_failure() {
        assert_eq!(report(&Done::NothingToRemove(Place::Desktop)).0, 0);
        assert_eq!(report(&Done::Installed(Place::Launcher)).0, 0);
        assert_eq!(report(&Done::Failed("denied".into())).0, 1);
    }
}
