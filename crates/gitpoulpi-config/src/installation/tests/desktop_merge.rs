//! The desktop workspace build joining its checkout's dev installation: the identity every rebuild
//! spelling keeps, and the one-time fold of the old portable entries (look, colour, tabs).

use super::*;

/// A Windows checkout with a desktop workspace, as the owner builds it.
fn desktop_checkout(root: &str) -> FakeFs {
    let mut fs = FakeFs::new(true);
    fs.checkout(root);
    fs.file(&format!(r"{root}\desktop\Cargo.toml"), "[workspace]");
    fs
}

#[test]
fn a_desktop_build_keeps_its_identity_across_every_rebuild_spelling() {
    // Every spelling one checkout's desktop exe takes on Windows across rebuilds: the plain path, the
    // `\\?\` form `canonicalize` gives, other case, `/` separators, the `.old` copy the build script
    // moves a running exe to, and the other profiles.
    let fs = desktop_checkout(r"D:\src\gitpoulpi");
    let want = id_of(
        &fs,
        r"D:\src\gitpoulpi\desktop\target\dist\gitpoulpi-desktop.exe",
    );
    assert_eq!(want.kind, Kind::Dev);
    for exe in [
        r"\\?\D:\src\gitpoulpi\desktop\target\dist\gitpoulpi-desktop.exe",
        r"d:\SRC\GitPoulpi\Desktop\Target\Dist\gitpoulpi-desktop.exe",
        "D:/src/gitpoulpi/desktop/target/dist/gitpoulpi-desktop.exe",
        r"D:\src\gitpoulpi\desktop\target\dist\gitpoulpi-desktop.exe.639010123456789012.old",
        r"D:\src\gitpoulpi\desktop\target\release\gitpoulpi-desktop.exe",
        r"D:\src\gitpoulpi\desktop\target\debug\gitpoulpi-desktop.exe",
        r"D:\src\gitpoulpi\target\dist\gitpoulpi.exe",
    ] {
        let got = id_of(&fs, exe);
        assert_eq!(got.id, want.id, "{exe}");
        assert_eq!(got.kind, Kind::Dev, "{exe}");
    }
}

/// The entry a build under `<checkout>\desktop\target\<profile>` had before it joined the checkout.
fn old_desktop_entry(path: &str, color: &str, theme: &str) -> InstallationEntry {
    InstallationEntry {
        path: path.to_string(),
        kind: Kind::Portable,
        name: "GitPoulpi (portable)".into(),
        logo_color: color.into(),
        desktop_look: [("theme".to_string(), theme.to_string())].into(),
        ..InstallationEntry::default()
    }
}

#[test]
fn the_old_desktop_entry_folds_into_the_checkouts_dev_entry() {
    let root = r"D:\src\gitpoulpi";
    let fs = desktop_checkout(root);
    let dev = id_of(
        &fs,
        &format!(r"{root}\desktop\target\dist\gitpoulpi-desktop.exe"),
    );
    let dist_dir = format!(r"{root}\desktop\target\dist");
    let release_dir = format!(r"{root}\desktop\target\release");
    let old_dist = hashed(Kind::Portable, dist_dir.clone(), None, true);
    let old_release = hashed(Kind::Portable, release_dir.clone(), None, true);
    let mut config = Config::default();
    // What the terminal UI of the checkout seeded long ago, plus a lane palette picked after the change.
    let mut dev_entry = new_entry(&dev, "GitPoulpi (dev)".into());
    dev_entry.logo_color = DEV_LOGO_COLOR.into();
    dev_entry
        .desktop_look
        .insert("graph_color_theme".into(), "neon".into());
    // Frozen at the default by that first write: not a choice.
    let default_theme = desktop_look_value(&crate::DesktopUiConfig::default(), "theme");
    dev_entry.desktop_look.insert("theme".into(), default_theme);
    config
        .installation
        .settings
        .insert(dev.id.clone(), dev_entry);
    config.installation.settings.insert(
        old_dist.id.clone(),
        old_desktop_entry(&dist_dir, "violet", "nord"),
    );
    let mut release = old_desktop_entry(&release_dir, "teal", "dusk");
    release.env = "Shared Env".into();
    config
        .installation
        .settings
        .insert(old_release.id.clone(), release);
    // Someone else's portable folder is not touched.
    config.installation.settings.insert(
        "other".into(),
        old_desktop_entry(r"D:\tools\gp", "green", "dawn"),
    );

    let merge = desktop_workspace_merge(&config, &dev, true).expect("a merge");
    assert_eq!(
        merge.entry.desktop_logo_color, "violet",
        "dist is preferred, as the desktop colour"
    );
    assert_eq!(
        merge.entry.logo_color, DEV_LOGO_COLOR,
        "the terminal colour is never the desktop's"
    );
    assert_eq!(merge.entry.desktop_look["theme"], "nord");
    assert_eq!(
        merge.entry.desktop_look["graph_color_theme"], "neon",
        "own value kept"
    );
    assert_eq!(
        merge.from,
        vec![
            (old_dist.id.clone(), old_dist.id.clone()),
            (old_release.id.clone(), "shared-env".to_string()),
        ]
    );
    assert!(!merge.primary);

    apply_desktop_merge(&mut config.installation, &dev.id, &merge);
    assert!(!config.installation.settings.contains_key(&old_dist.id));
    assert!(!config.installation.settings.contains_key(&old_release.id));
    assert!(config.installation.settings.contains_key("other"));
    assert_eq!(effective(&config, &dev).logo_color, DEV_LOGO_COLOR);
    assert_eq!(effective(&config, &dev).desktop_logo_color, "violet");
    let desk = effective_desktop_look(&config, &crate::DesktopUiConfig::default(), &dev.id);
    assert_eq!(desk["theme"], "nord");
    // Once done, nothing is left to merge.
    assert_eq!(desktop_workspace_merge(&config, &dev, true), None);
}

#[test]
fn a_chosen_dev_colour_stays_and_the_primary_role_moves_over() {
    let root = "/src/gitpoulpi";
    let mut fs = FakeFs::new(false);
    fs.checkout(root);
    fs.file("/src/gitpoulpi/desktop/Cargo.toml", "[workspace]");
    let dev = id_of(
        &fs,
        "/src/gitpoulpi/desktop/target/release/gitpoulpi-desktop",
    );
    let old_dir = "/src/gitpoulpi/desktop/target/release";
    let old = hashed(Kind::Portable, old_dir.into(), None, false);
    let mut config = Config::default();
    let mut dev_entry = new_entry(&dev, "GitPoulpi (dev)".into());
    dev_entry.logo_color = "ocean".into();
    config
        .installation
        .settings
        .insert(dev.id.clone(), dev_entry);
    config
        .installation
        .settings
        .insert(old.id.clone(), old_desktop_entry(old_dir, "teal", "nord"));
    config.installation.primary = Some(old.id.clone());
    let merge = desktop_workspace_merge(&config, &dev, false).unwrap();
    assert_eq!(
        merge.entry.logo_color, "ocean",
        "a colour picked for the dev build stays"
    );
    assert_eq!(merge.entry.desktop_logo_color, "teal");
    assert!(merge.primary);
    apply_desktop_merge(&mut config.installation, &dev.id, &merge);
    assert_eq!(
        config.installation.primary.as_deref(),
        Some(dev.id.as_str())
    );

    // A first run with no dev entry yet starts from the dev defaults.
    let mut config = Config::default();
    config
        .installation
        .settings
        .insert(old.id.clone(), old_desktop_entry(old_dir, "teal", "nord"));
    let merge = desktop_workspace_merge(&config, &dev, false).unwrap();
    assert_eq!(merge.entry.kind, Kind::Dev);
    assert_eq!(merge.entry.path, root);
    assert_eq!(merge.entry.logo_color, DEV_LOGO_COLOR);
    assert_eq!(merge.entry.desktop_logo_color, "teal");
    // Not a checkout: nothing to do.
    let portable = id_of(&FakeFs::new(false), "/opt/gp/gitpoulpi-desktop");
    assert_eq!(desktop_workspace_merge(&config, &portable, false), None);
}

/// The owner's case: the terminal builds of the checkout wear an explicitly chosen `sun` (the dev default's
/// slug, so it cannot be told apart from it) and the old desktop entry wore `magenta`. The merge puts
/// `magenta` into the desktop colour and never into the terminal one; a desktop colour the dev entry
/// already has stays.
#[test]
fn the_merge_never_writes_the_desktop_colour_into_the_terminal_colour() {
    let mut fs = FakeFs::new(false);
    fs.checkout("/co");
    fs.file("/co/desktop/Cargo.toml", "[workspace]");
    let dev = id_of(&fs, "/co/desktop/target/dist/gitpoulpi-desktop");
    let old_dir = "/co/desktop/target/dist";
    let old = hashed(Kind::Portable, old_dir.into(), None, false);
    let mut config = Config::default();
    let mut dev_entry = new_entry(&dev, "GitPoulpi (dev)".into());
    dev_entry.logo_color = "sun".into();
    config
        .installation
        .settings
        .insert(dev.id.clone(), dev_entry.clone());
    config.installation.settings.insert(
        old.id.clone(),
        old_desktop_entry(old_dir, "magenta", "nord"),
    );
    let merge = desktop_workspace_merge(&config, &dev, false).unwrap();
    assert_eq!(merge.entry.logo_color, "sun");
    assert_eq!(merge.entry.desktop_logo_color, "magenta");
    apply_desktop_merge(&mut config.installation, &dev.id, &merge);
    let eff = effective(&config, &dev);
    assert_eq!(
        (eff.logo_color.as_str(), eff.desktop_logo_color.as_str()),
        ("sun", "magenta")
    );

    // A desktop colour of its own (a newer old entry: its `desktop_logo_color` wins over its terminal one).
    let mut config = Config::default();
    dev_entry.desktop_logo_color = "ocean".into();
    config
        .installation
        .settings
        .insert(dev.id.clone(), dev_entry.clone());
    let mut newer = old_desktop_entry(old_dir, "teal", "nord");
    newer.desktop_logo_color = "violet".into();
    config
        .installation
        .settings
        .insert(old.id.clone(), newer.clone());
    let merge = desktop_workspace_merge(&config, &dev, false).unwrap();
    assert_eq!(
        merge.entry.desktop_logo_color, "ocean",
        "the dev entry's own stays"
    );
    assert_eq!(merge.entry.logo_color, "sun");
    dev_entry.desktop_logo_color.clear();
    config
        .installation
        .settings
        .insert(dev.id.clone(), dev_entry);
    let merge = desktop_workspace_merge(&config, &dev, false).unwrap();
    assert_eq!(merge.entry.desktop_logo_color, "violet");
    assert_eq!(merge.entry.logo_color, "sun");
}

fn tabs_text(list: &[(&str, bool)]) -> String {
    list.iter()
        .map(|(p, a)| format!("[[tabs]]\nrepo_path = '{p}'\nactive = {a}\n"))
        .collect()
}

fn tabs_of(file: &Path) -> Vec<(String, bool)> {
    let v: toml::Value = toml::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    v["tabs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            (
                t["repo_path"].as_str().unwrap().to_string(),
                t["active"].as_bool().unwrap(),
            )
        })
        .collect()
}

#[test]
fn the_old_desktop_tabs_join_the_dev_environment() {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("old");
    let to = dir.path().join("new");
    std::fs::create_dir_all(&from).unwrap();
    std::fs::create_dir_all(&to).unwrap();
    std::fs::write(
        from.join("default.toml"),
        tabs_text(&[("/r/alpha", false), ("/r/beta", true), ("/r/gamma", false)]),
    )
    .unwrap();
    std::fs::write(from.join("work.toml"), tabs_text(&[("/r/w", true)])).unwrap();
    std::fs::write(from.join("empty.toml"), tabs_text(&[("/r/e", true)])).unwrap();
    std::fs::write(from.join("last-session"), "work").unwrap();
    std::fs::write(from.join("default.port"), "1234").unwrap();
    // The new environment already has the tab opened after the change, and an empty list.
    std::fs::write(to.join("default.toml"), tabs_text(&[("/r/gamma", true)])).unwrap();
    std::fs::write(to.join("empty.toml"), "radar_closed = true\n").unwrap();

    merge_session_dirs(&from, &to);

    let merged = std::fs::read_to_string(to.join("default.toml")).unwrap();
    let s = |p: &str, a: bool| (p.to_string(), a);
    assert_eq!(
        tabs_of(&to.join("default.toml")),
        vec![
            s("/r/gamma", true),
            s("/r/alpha", false),
            s("/r/beta", false)
        ]
    );
    assert_eq!(tabs_of(&to.join("work.toml")), vec![s("/r/w", true)]);
    assert_eq!(
        tabs_of(&to.join("empty.toml")),
        vec![s("/r/e", true)],
        "an empty list takes the old one as it was"
    );
    assert_eq!(
        std::fs::read_to_string(to.join("last-session")).unwrap(),
        "work"
    );
    assert!(!to.join("default.port").exists(), "discovery files stay");
    assert!(
        from.join("default.toml").exists(),
        "the old folder is left alone"
    );
    // A second run changes nothing.
    merge_session_dirs(&from, &to);
    assert_eq!(
        std::fs::read_to_string(to.join("default.toml")).unwrap(),
        merged
    );
}
