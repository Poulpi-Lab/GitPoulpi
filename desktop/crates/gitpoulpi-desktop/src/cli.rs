//! The command line. The terminal UI's launch options where they mean something to a window (`gitpoulpi`
//! with no subcommand: `-s/--session`, `--repo`, `-a/--add [path]`, `--no-raise`, `--launcher`, `-h`,
//! `-V`, spelled the same way, `crates/gitpoulpi-tui/src/standalone.rs`), the desktop's own (`--theme`,
//! `--lane-theme`, `--lang`), and `--new-window` (`gitpoulpi launch`'s). `--cwd-file` ("Quit and cd here",
//! the shell wrapper's) has no meaning for a window and stays an unknown option. The terminal UI's parsing
//! is private to its crate and not shared, so it is repeated here, with its tests' cases.

use std::path::PathBuf;

use gitpoulpi_i18n::Lang;

use crate::app::Overrides;

#[derive(Debug, PartialEq)]
pub struct Args {
    /// Repository (or a folder inside one) to open; the current directory when absent.
    pub repo: PathBuf,
    pub overrides: Overrides,
    /// The daemon session to join; the repository's default session (the one the terminal UI and the
    /// CLI use for it) when absent.
    pub session: Option<String>,
    /// A repository path was given (else `repo` is the current directory).
    pub explicit_repo: bool,
    /// Started from a desktop or Start menu shortcut (`--launcher`).
    pub launcher: bool,
    /// `-a` / `--add`: `Some(None)` for the bare flag (the current directory), `Some(Some(path))` with a
    /// folder. A tab of the desktop window that is already open, whatever "Reuse an existing window" says.
    pub add: Option<Option<PathBuf>>,
    /// `--no-raise`: the window that gets the tab is not brought forward.
    pub no_raise: bool,
    /// `--new-window`: a window of its own, even when one is open.
    pub new_window: bool,
    /// `-h` / `--help`.
    pub help: bool,
    /// `-V` / `--version`.
    pub version: bool,
    /// `--shortcut install|remove [place]`: make or remove the window's shortcut and exit (the installers'
    /// way, `shortcut_cmd`).
    pub shortcut: Option<crate::shortcut_cmd::Request>,
}

// i18n-scan: off
/// What `--help` prints (English, like every command line of GitPoulpi).
pub const USAGE: &str = "\
Usage: gitpoulpi-desktop [PATH] [-s|--session <name>] [--repo <path>] [-a|--add [path]]
                         [--no-raise] [--new-window] [--launcher]
                         [--theme <slug>] [--lane-theme <slug>] [--lang <code>]

  PATH, --repo <path>   Open this repository (or a folder inside one) instead of
                        the current directory's.
  -s, --session <name>  Named session to join. Omitted, it is derived from the
                        repository's root, as in the terminal UI and the CLI.
  -a, --add [path]      Open the folder (default: the current directory) as a
                        tab of the desktop window that is already open, even
                        when \"Reuse an existing window\" is off. None open:
                        start a window on that folder.
      --no-raise        Do not bring the existing window forward.
      --new-window      Open a window of its own, even when one is open.
      --launcher        Started by a desktop / Start menu shortcut.
      --shortcut install|remove [launcher|desktop|startmenu]
                        Create or remove this program's shortcut and exit.
      --theme <slug>    Colour theme for this run.
      --lane-theme <slug>
                        Graph lane colours for this run.
      --lang <code>     Interface language for this run.
  -V, --version         Print the version.
  -h, --help            Print this message.

With \"Reuse an existing window\" on (Settings > Launcher, the default), a start
while a desktop window is open adds the folder as a tab of that window, brings it
forward and exits.";
// i18n-scan: on

/// Parses the arguments after the program name. An unknown option or a missing value is an error
/// message ready to print.
pub fn parse(
    args: impl IntoIterator<Item = String>,
    default_repo: PathBuf,
) -> Result<Args, String> {
    let mut out = Args {
        repo: default_repo,
        overrides: Overrides::default(),
        session: None,
        explicit_repo: false,
        launcher: false,
        add: None,
        no_raise: false,
        new_window: false,
        help: false,
        version: false,
        shortcut: None,
    };
    let mut it = args.into_iter().peekable();
    while let Some(arg) = it.next() {
        // `--name=value` is `--name value` for the options that take one.
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n.to_string(), Some(v.to_string())),
            _ => (arg.clone(), None),
        };
        let takes_value = matches!(
            name.as_str(),
            "--theme" | "--lane-theme" | "--lang" | "-s" | "--session" | "--repo" | "--add"
        );
        if inline.is_some() && !takes_value {
            return Err(format!("unknown option: {arg}"));
        }
        let mut value = |what: &str| match inline.clone() {
            Some(v) => Ok(v),
            None => it.next().ok_or_else(|| format!("{what} needs a value")),
        };
        match name.as_str() {
            "-h" | "--help" => out.help = true,
            "-V" | "--version" => out.version = true,
            "--theme" => out.overrides.theme = Some(value("--theme")?),
            "--lane-theme" => out.overrides.lane_theme = Some(value("--lane-theme")?),
            "-s" | "--session" => {
                let name = value(&name)?;
                if name.trim().is_empty() {
                    return Err("session name cannot be empty".to_string());
                }
                out.session = Some(gitpoulpi_config::sanitize_session_name(&name));
            }
            "--lang" => {
                let code = value("--lang")?;
                out.overrides.lang =
                    Some(Lang::parse(&code).ok_or_else(|| format!("unknown language: {code}"))?);
            }
            "--repo" => {
                out.repo = PathBuf::from(value("--repo")?);
                out.explicit_repo = true;
            }
            "-a" | "--add" => {
                // A following word that starts with `-` is another option, not the folder.
                let path = match inline {
                    Some(v) => Some(v),
                    None => it.next_if(|next| !next.starts_with('-')),
                };
                out.add = Some(path.map(PathBuf::from));
            }
            "--no-raise" => out.no_raise = true,
            "--new-window" => out.new_window = true,
            "--launcher" => out.launcher = true,
            "--shortcut" => {
                let op = it
                    .next()
                    .ok_or_else(|| "--shortcut needs install or remove".to_string())?;
                let place = it.next_if(|next| !next.starts_with('-'));
                out.shortcut = Some(crate::shortcut_cmd::parse(&op, place.as_deref())?);
            }
            // macOS hands a program started from Finder a process serial number: not a folder.
            other if other.starts_with("-psn_") => {}
            other if other.starts_with('-') && other != "-" => {
                return Err(format!("unknown option: {other}"))
            }
            _ => {
                out.repo = PathBuf::from(arg);
                out.explicit_repo = true;
            }
        }
    }
    Ok(out)
}

/// Whether this start is the macOS `.app` bundle opened from Finder or the Dock: the program sits in
/// `<name>.app/Contents/MacOS/` and runs from `/` (where Launch Services starts every application). A start
/// from a terminal through a link to the same program keeps its own folder.
pub fn started_by_finder(exe: &std::path::Path, cwd: &std::path::Path) -> bool {
    let in_bundle = exe
        .parent()
        .filter(|d| d.ends_with("Contents/MacOS"))
        .and_then(|d| d.parent()?.parent())
        .and_then(|app| app.extension())
        .is_some_and(|e| e == "app");
    in_bundle && cwd == std::path::Path::new("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(args: &[&str]) -> Result<Args, String> {
        parse(args.iter().map(|s| s.to_string()), PathBuf::from("."))
    }

    #[test]
    fn no_arguments_opens_the_default_repository() {
        let a = parse_strs(&[]).unwrap();
        assert_eq!(a.repo, PathBuf::from("."));
        assert_eq!(a.overrides, Overrides::default());
        assert_eq!(a.add, None);
        assert!(!a.no_raise && !a.new_window && !a.help && !a.version);
    }

    #[test]
    fn options_and_a_path_in_any_order() {
        let a = parse_strs(&["--theme", "nord", "/some/repo", "--lang", "fr"]).unwrap();
        assert_eq!(a.repo, PathBuf::from("/some/repo"));
        assert_eq!(a.overrides.theme.as_deref(), Some("nord"));
        assert_eq!(a.overrides.lang, Some(Lang::Fr));
        let b = parse_strs(&["--theme=nord", "--repo=/r"]).unwrap();
        assert_eq!(b.overrides.theme.as_deref(), Some("nord"));
        assert_eq!(b.repo, PathBuf::from("/r"));
        assert!(b.explicit_repo);
    }

    #[test]
    fn a_session_can_be_named_as_in_the_terminal_ui() {
        assert_eq!(parse_strs(&[]).unwrap().session, None);
        for args in [
            &["--session", "work"][..],
            &["-s", "work"],
            &["--session=work"],
        ] {
            assert_eq!(parse_strs(args).unwrap().session.as_deref(), Some("work"));
        }
        assert!(parse_strs(&["--session"]).is_err());
        assert!(parse_strs(&["-s", ""]).is_err());
    }

    #[test]
    fn add_takes_an_optional_folder_like_the_terminal_ui() {
        // The cases of the terminal UI's `take_add` tests (`standalone.rs`).
        let a = parse_strs(&["--add"]).unwrap();
        assert_eq!(a.add, Some(None));
        assert!(!a.explicit_repo);
        let a = parse_strs(&["-a"]).unwrap();
        assert_eq!(a.add, Some(None));
        let a = parse_strs(&["--add", "../x", "-s", "w"]).unwrap();
        assert_eq!(a.add, Some(Some(PathBuf::from("../x"))));
        assert_eq!(a.session.as_deref(), Some("w"));
        let a = parse_strs(&["--add=/p/q"]).unwrap();
        assert_eq!(a.add, Some(Some(PathBuf::from("/p/q"))));
        let a = parse_strs(&["--add", "--no-raise"]).unwrap();
        assert_eq!(a.add, Some(None));
        assert!(a.no_raise);
    }

    #[test]
    fn the_window_flags() {
        assert!(parse_strs(&["--new-window"]).unwrap().new_window);
        assert!(parse_strs(&["-h"]).unwrap().help);
        assert!(parse_strs(&["--help"]).unwrap().help);
        assert!(parse_strs(&["-V"]).unwrap().version);
        assert!(parse_strs(&["--version"]).unwrap().version);
    }

    #[test]
    fn the_launcher_flag_marks_a_start_from_a_shortcut() {
        // The shortcuts the launcher writes pass it (Settings > Launcher, `gitpoulpi_config::desktop`).
        assert!(!parse_strs(&[]).unwrap().launcher);
        let a = parse_strs(&["--launcher"]).unwrap();
        assert!(a.launcher);
        assert!(!a.explicit_repo, "no folder: the start tab decides");
    }

    #[test]
    fn the_installers_shortcut_command_and_the_finder_serial_number_parse() {
        use gitpoulpi_config::desktop::Place;
        let a = parse_strs(&["--shortcut", "install", "startmenu"]).unwrap();
        assert_eq!(
            a.shortcut,
            Some(crate::shortcut_cmd::Request {
                install: true,
                place: Place::StartMenu
            })
        );
        // The place is optional, and a following option is not one.
        let a = parse_strs(&["--shortcut", "remove", "--launcher"]).unwrap();
        assert_eq!(a.shortcut.unwrap().place, Place::Launcher);
        assert!(a.launcher);
        assert!(parse_strs(&["--shortcut"]).is_err());
        assert!(parse_strs(&["--shortcut", "make"]).is_err());
        // A start from Finder: no folder, no error.
        let a = parse_strs(&["-psn_0_12345"]).unwrap();
        assert!(!a.explicit_repo);
    }

    #[test]
    fn only_the_bundle_started_from_the_root_folder_is_a_finder_start() {
        let exe =
            PathBuf::from("/Applications/GitPoulpi Desktop.app/Contents/MacOS/gitpoulpi-desktop");
        assert!(started_by_finder(&exe, &PathBuf::from("/")));
        assert!(!started_by_finder(&exe, &PathBuf::from("/Users/me/repo")));
        assert!(!started_by_finder(
            &PathBuf::from("/home/me/.local/opt/gitpoulpi-desktop/gitpoulpi-desktop"),
            &PathBuf::from("/")
        ));
    }

    #[test]
    fn bad_input_is_reported() {
        assert!(parse_strs(&["--theme"]).is_err());
        assert_eq!(
            parse_strs(&["--nope"]).unwrap_err(),
            "unknown option: --nope"
        );
        assert_eq!(parse_strs(&["-x"]).unwrap_err(), "unknown option: -x");
        // The shell wrapper's option means nothing to a window.
        assert!(parse_strs(&["--cwd-file", "f"]).is_err());
        assert!(parse_strs(&["--no-raise=1"]).is_err());
        assert!(parse_strs(&["--lang", "xx-not-a-language"]).is_err());
    }
}
