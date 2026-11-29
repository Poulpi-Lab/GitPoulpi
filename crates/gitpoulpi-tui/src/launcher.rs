//! The TUI side of desktop shortcuts. The machine and the blocking jobs are
//! `gitpoulpi_link::launcher`, shared by every frontend; this module draws the
//! icon in the user's logo color from the terminal's sprite and keeps the old
//! paths.

pub(crate) use gitpoulpi_link::launcher::*;

use gitpoulpi_config::desktop::IconSet;
#[cfg(test)]
use {
    gitpoulpi_config::desktop::{Dirs, InstallCtx, Place},
    gitpoulpi_config::open_in::Os,
    std::path::PathBuf,
    std::sync::Arc,
};

/// This machine, with the terminal's own icon renderer. Blocking: lists every
/// `PATH` directory once.
pub(crate) fn real_env() -> Env {
    Env::real(icon_set)
}

/// The pixel octopus in colorway `slug` as the icon set shortcuts use.
pub(crate) fn icon_set(slug: &str) -> IconSet {
    let way = &crate::logo_colors::ways()[crate::logo_colors::index_of(slug)];
    let sprite = crate::logo_colors::bitmap(way, 1.0, false, 0.0, (0, 0));
    let mut pngs = Vec::new();
    for side in [16u32, 32, 48, 256] {
        let mut scaled = crate::terminal_image::Bitmap::transparent(side, side);
        for y in 0..side {
            for x in 0..side {
                let (sx, sy) = (x * sprite.width / side, y * sprite.height / side);
                if let Some((r, g, b, a)) = sprite.rgba(sx, sy) {
                    if a > 0 {
                        scaled.set_pixel(x, y, (r, g, b));
                    }
                }
            }
        }
        if let Some(png) = crate::terminal_image::png_bytes(&scaled) {
            pngs.push((side, png));
        }
    }
    IconSet { pngs }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_config::desktop::State;

    fn env(root: &std::path::Path, has: &'static [&'static str]) -> Env {
        std::fs::create_dir_all(root.join("Desktop")).unwrap();
        Env {
            icons: icon_set,
            os: Os::Linux,
            dirs: Dirs {
                applications: root.join("data/applications"),
                icon_root: root.join("data/icons/hicolor"),
                desktop: Some(root.join("Desktop")),
                ..Dirs::default()
            },
            exe: PathBuf::from("/opt/gp/gitpoulpi"),
            launch_exe: None,
            newest: false,
            has: Arc::new(move |p| has.contains(&p)),
            which: Arc::new(|_| None),
            refresh_icon_cache: false,
            ctx: InstallCtx::legacy(),
            submenu: String::new(),
        }
    }

    fn pixel(png: &[u8], x: usize, y: usize) -> [u8; 4] {
        let mut reader = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        let i = (y * info.width as usize + x) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    }

    #[test]
    fn install_remove_round_trip_in_a_temp_dir_names_the_chosen_terminal() {
        let tmp = tempfile::tempdir().unwrap();
        let e = env(tmp.path(), &["kitty", "foot"]);
        assert_eq!(
            run(&e, "auto", "", Op::Install(Place::Launcher)),
            Done::Installed(Place::Launcher)
        );
        let text = std::fs::read_to_string(e.dirs.applications.join("gitpoulpi.desktop")).unwrap();
        assert!(
            text.contains("Exec=kitty --class gitpoulpi /opt/gp/gitpoulpi --launcher\n"),
            "{text}"
        );
        let snap = snapshot(&e, "auto", "");
        assert_eq!(snap.resolved, Some("kitty"));
        assert_eq!(snap.rows[0].status.state, State::Installed);
        assert_eq!(snap.rows[1].status.state, State::NotInstalled);
        // Another terminal in the setting: outdated until the sync rewrites it.
        assert_eq!(
            snapshot(&e, "foot", "").rows[0].status.state,
            State::Outdated
        );
        assert_eq!(
            run(&e, "auto", "", Op::Remove(Place::Launcher)),
            Done::Removed(Place::Launcher)
        );
        assert_eq!(
            run(&e, "auto", "", Op::Remove(Place::Launcher)),
            Done::NothingToRemove(Place::Launcher)
        );
    }

    #[test]
    fn no_terminal_installed_is_reported_not_written() {
        let tmp = tempfile::tempdir().unwrap();
        let e = env(tmp.path(), &[]);
        assert_eq!(
            run(&e, "auto", "", Op::Install(Place::Launcher)),
            Done::NoTerminal
        );
        assert!(!e.dirs.applications.exists());
    }

    #[test]
    fn the_icon_is_the_octopus_in_the_chosen_colorway() {
        let ways = crate::logo_colors::ways();
        if ways.len() < 2 {
            return;
        }
        let (a, b) = (&ways[0].slug, &ways[1].slug);
        let (ia, ib) = (icon_set(a), icon_set(b));
        let big = |s: &IconSet| s.pngs.iter().find(|(n, _)| *n == 256).unwrap().1.clone();
        assert_ne!(big(&ia), big(&ib));
        // Every opaque pixel of the 256 px icon is a pixel of that colorway's sprite.
        let sprite = crate::logo_colors::bitmap(&ways[0], 1.0, false, 0.0, (0, 0));
        for (x, y) in [(128usize, 100usize), (128, 140), (90, 120), (60, 200)] {
            let want = sprite.rgba((x / 2) as u32, (y / 2) as u32).unwrap();
            let got = pixel(&big(&ia), x, y);
            assert_eq!(got, [want.0, want.1, want.2, want.3], "({x},{y})");
        }
    }

    /// The icon file our launcher entry names (its name changes with the
    /// color so launchers that cache icons see the new one).
    fn named_icon(e: &Env) -> std::path::PathBuf {
        let text = std::fs::read_to_string(e.dirs.applications.join("gitpoulpi.desktop")).unwrap();
        let name = text.lines().find_map(|l| l.strip_prefix("Icon=")).unwrap();
        e.dirs.icon_root.join(format!("256x256/apps/{name}.png"))
    }

    #[test]
    fn refresh_icons_rewrites_only_icons_of_shortcuts_we_made() {
        let ways = crate::logo_colors::ways();
        if ways.len() < 2 {
            return;
        }
        let (a, b) = (&ways[0].slug, &ways[1].slug);
        let tmp = tempfile::tempdir().unwrap();
        let e = env(tmp.path(), &["kitty"]);
        let apps = e.dirs.icon_root.join("256x256/apps");
        // No shortcut: nothing is written, not even the icon.
        assert!(!refresh_icons(&e, "auto", b));
        assert!(!apps.exists());
        // One of ours: the pixels become the new colorway's.
        run(&e, "auto", a, Op::Install(Place::Launcher));
        let old = named_icon(&e);
        assert!(!refresh_icons(&e, "auto", a), "same color: nothing to do");
        assert!(refresh_icons(&e, "auto", b));
        let icon = named_icon(&e);
        assert_ne!(icon, old, "a new color is a new icon name");
        assert!(!old.exists());
        let want = icon_set(b);
        assert_eq!(std::fs::read(&icon).unwrap(), want.largest().unwrap());
        assert_eq!(
            pixel(&std::fs::read(&icon).unwrap(), 128, 140),
            pixel(want.largest().unwrap(), 128, 140)
        );
        // A .desktop that is not ours: left alone.
        std::fs::write(
            e.dirs.applications.join("gitpoulpi.desktop"),
            "[Desktop Entry]\n",
        )
        .unwrap();
        assert!(!refresh_icons(&e, "auto", a));
        assert_eq!(std::fs::read(&icon).unwrap(), want.largest().unwrap());
    }

    #[test]
    fn a_changed_logo_color_refreshes_the_icon_of_an_existing_shortcut() {
        let ways = crate::logo_colors::ways();
        if ways.len() < 2 {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let e = env(tmp.path(), &["kitty"]);
        run(&e, "auto", &ways[0].slug, Op::Install(Place::Launcher));
        let before = std::fs::read(named_icon(&e)).unwrap();
        snapshot(&e, "auto", &ways[1].slug);
        let icon = named_icon(&e);
        assert_ne!(std::fs::read(&icon).unwrap(), before);
        assert_eq!(
            std::fs::read(&icon).unwrap(),
            icon_set(&ways[1].slug).largest().unwrap()
        );
    }
}

#[cfg(test)]
mod sync_tests {
    use super::*;
    use gitpoulpi_config::desktop::State;

    fn env(root: &std::path::Path, has: &'static [&'static str]) -> Env {
        std::fs::create_dir_all(root.join("Desktop")).unwrap();
        Env {
            icons: icon_set,
            os: Os::Linux,
            dirs: Dirs {
                applications: root.join("data/applications"),
                icon_root: root.join("data/icons/hicolor"),
                desktop: Some(root.join("Desktop")),
                ..Dirs::default()
            },
            exe: PathBuf::from("/opt/gp/gitpoulpi"),
            launch_exe: None,
            newest: false,
            has: Arc::new(move |p| has.contains(&p)),
            which: Arc::new(|_| None),
            refresh_icon_cache: false,
            ctx: InstallCtx::legacy(),
            submenu: String::new(),
        }
    }

    fn entry(e: &Env) -> std::path::PathBuf {
        e.dirs.applications.join("gitpoulpi.desktop")
    }

    #[test]
    fn a_changed_terminal_rewrites_our_shortcut_in_place() {
        let tmp = tempfile::tempdir().unwrap();
        let e = env(tmp.path(), &["kitty", "foot"]);
        run(&e, "kitty", "", Op::Install(Place::Launcher));
        assert!(!sync_shortcuts(&e, "kitty", ""), "nothing to do");
        assert!(sync_shortcuts(&e, "foot", ""));
        let text = std::fs::read_to_string(entry(&e)).unwrap();
        assert!(
            text.contains("Exec=foot --app-id=gitpoulpi /opt/gp/gitpoulpi --launcher\n"),
            "{text}"
        );
        assert!(text.contains("X-GitPoulpi=1"), "{text}");
        assert_eq!(
            snapshot(&e, "foot", "").rows[0].status.state,
            State::Installed
        );
        // The Desktop copy was never made, so it is still not created.
        assert!(!tmp.path().join("Desktop/gitpoulpi.desktop").exists());
    }

    #[test]
    fn a_file_that_is_not_ours_is_left_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let e = env(tmp.path(), &["kitty", "foot"]);
        std::fs::create_dir_all(&e.dirs.applications).unwrap();
        std::fs::write(entry(&e), "[Desktop Entry]\nExec=mine\n").unwrap();
        assert!(!sync_shortcuts(&e, "foot", ""));
        assert_eq!(
            std::fs::read_to_string(entry(&e)).unwrap(),
            "[Desktop Entry]\nExec=mine\n"
        );
    }

    #[test]
    fn nothing_is_created_when_there_is_no_shortcut() {
        let tmp = tempfile::tempdir().unwrap();
        let e = env(tmp.path(), &["kitty"]);
        assert!(!sync_shortcuts(&e, "kitty", ""));
        assert!(!e.dirs.applications.exists());
        assert!(!tmp.path().join("Desktop/gitpoulpi.desktop").exists());
    }

    /// Two TUIs of one checkout (dist, release) must not rewrite the shortcut
    /// in turn: in newest mode neither does, otherwise each one does.
    #[test]
    fn newest_mode_stops_the_dist_and_release_tuis_rewriting_each_others_shortcuts() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("co");
        std::fs::create_dir_all(root.join("crates/gitpoulpi-tui")).unwrap();
        std::fs::write(root.join("Cargo.toml"), "").unwrap();
        let mk = |profile: &str| {
            let dir = root.join("target").join(profile);
            std::fs::create_dir_all(&dir).unwrap();
            let p = dir.join("gitpoulpi-tui");
            std::fs::write(&p, "").unwrap();
            p
        };
        let (dist, release) = (mk("dist"), mk("release"));
        let machine = tmp.path().join("m");
        let from = |exe: &std::path::Path, newest: bool| Env {
            icons: icon_set,
            exe: exe.to_path_buf(),
            newest,
            ..env(&machine, &["kitty"])
        };
        let entry = machine.join("data/applications/gitpoulpi.desktop");
        // Without newest mode: the shortcut follows whichever TUI started last.
        assert_eq!(
            run(
                &from(&dist, false),
                "kitty",
                "",
                Op::Install(Place::Launcher)
            ),
            Done::Installed(Place::Launcher)
        );
        assert!(sync_shortcuts(&from(&release, false), "kitty", ""));
        assert!(sync_shortcuts(&from(&dist, false), "kitty", ""));
        // Newest mode: the entry (naming dist) is up to date for both.
        let before = std::fs::read_to_string(&entry).unwrap();
        assert!(!sync_shortcuts(&from(&release, true), "kitty", ""));
        assert!(!sync_shortcuts(&from(&dist, true), "kitty", ""));
        assert_eq!(std::fs::read_to_string(&entry).unwrap(), before);
        assert_eq!(
            snapshot(&from(&release, true), "kitty", "").rows[0]
                .status
                .state,
            State::Installed
        );
    }
}

#[cfg(test)]
mod color_change_tests {
    use super::*;
    use gitpoulpi_config::desktop::State;

    fn env(root: &std::path::Path) -> Env {
        Env {
            icons: icon_set,
            os: Os::Linux,
            dirs: Dirs {
                applications: root.join("data/applications"),
                icon_root: root.join("data/icons/hicolor"),
                desktop: None,
                ..Dirs::default()
            },
            exe: PathBuf::from("/opt/gp/gitpoulpi"),
            launch_exe: None,
            newest: false,
            has: Arc::new(|p| p == "kitty"),
            which: Arc::new(|_| None),
            refresh_icon_cache: false,
            ctx: InstallCtx::legacy(),
            submenu: String::new(),
        }
    }

    fn icon_line(e: &Env) -> String {
        let text = std::fs::read_to_string(e.dirs.applications.join("gitpoulpi.desktop")).unwrap();
        text.lines()
            .find(|l| l.starts_with("Icon="))
            .unwrap()
            .to_string()
    }

    #[test]
    fn status_reports_a_stale_icon_without_healing_and_sync_repaints_it() {
        let ways = crate::logo_colors::ways();
        if ways.len() < 2 {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let e = env(tmp.path());
        run(&e, "auto", &ways[0].slug, Op::Install(Place::Launcher));
        let old = icon_line(&e);
        // The colour changed: a read says so and writes nothing.
        let snap = snapshot_with(&e, "auto", &ways[1].slug, false);
        assert!(snap.rows[0].status.icon_stale);
        assert_eq!(snap.rows[0].status.state, State::Installed);
        assert_eq!(icon_line(&e), old);
        // What `installation set logo_color` runs: the Icon= name follows.
        assert!(sync_shortcuts(&e, "auto", &ways[1].slug));
        assert_ne!(icon_line(&e), old);
        assert!(
            !snapshot_with(&e, "auto", &ways[1].slug, false).rows[0]
                .status
                .icon_stale
        );
    }
}
