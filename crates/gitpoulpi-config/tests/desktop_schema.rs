//! `desktop.toml`: the schema, its drift guard against the terminal UI's
//! `[ui]`, the loader, the sparse writers, the environment layer and the
//! per-installation desktop look. Public API only, temp directories only.

use std::path::Path;

use gitpoulpi_config::desktop_ui_file::{DesktopSettings, DESKTOP_LIVE_KEYS};
use gitpoulpi_config::split::{Home, KEY_HOME};
use gitpoulpi_config::{
    Config, ConfigPaths, DesktopColumnWidths, DesktopConfig, DesktopUiConfig, Source,
    DESKTOP_ONLY_KEYS, LIVE_KEYS,
};

fn json_keys<T: serde::Serialize>(value: &T) -> Vec<String> {
    serde_json::to_value(value)
        .unwrap()
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect()
}

#[test]
fn desktop_ui_holds_every_per_interface_key_and_no_terminal_only_one() {
    let desktop = json_keys(&DesktopUiConfig::default());
    let terminal = serde_json::to_value(Config::default().ui).unwrap();
    let defaults = serde_json::to_value(DesktopUiConfig::default()).unwrap();

    for (key, home) in KEY_HOME {
        let Some(name) = key.strip_prefix("ui.") else {
            continue;
        };
        let present = desktop.iter().any(|k| k == name);
        // Legacy, read only and never serialized: the old meaning of WS.
        if name == "diff_show_whitespace" {
            continue;
        }
        match home {
            Home::PerInterface => {
                // `diff_view_mode` is never serialized; it is TUI-only anyway.
                assert!(
                    present,
                    "{key} is per-interface but missing in desktop.toml"
                );
                // The one declared exception: the desktop draws avatars in
                // the graph by default (pinned by its own test below).
                if name == "avatars" {
                    continue;
                }
                assert_eq!(
                    defaults[name], terminal[name],
                    "{key} default drifted from the terminal UI"
                );
            }
            Home::Tui | Home::Common => {
                assert!(!present, "{key} is {home:?} and must not be a desktop key");
            }
        }
    }
    // The rest are the declared desktop-only keys, nothing else.
    for name in &desktop {
        let classified = KEY_HOME.iter().any(|(k, _)| *k == format!("ui.{name}"));
        assert!(
            classified || DESKTOP_ONLY_KEYS.contains(&name.as_str()),
            "ui.{name} is neither classified nor declared desktop-only"
        );
    }
    for name in DESKTOP_ONLY_KEYS {
        assert!(desktop.iter().any(|k| k == name), "{name} is not a key");
        assert!(
            !KEY_HOME.iter().any(|(k, _)| *k == format!("ui.{name}")),
            "{name} is desktop-only but classified"
        );
    }
}

#[test]
fn the_desktop_live_keys_are_the_per_interface_live_keys() {
    let mut expected: Vec<String> = LIVE_KEYS
        .iter()
        .filter(|k| {
            k.starts_with("ui.") && gitpoulpi_config::split::home_of(k) == Home::PerInterface
        })
        .map(|k| format!("desktop.{k}"))
        .collect();
    let mut actual: Vec<String> = DESKTOP_LIVE_KEYS.iter().map(|k| k.to_string()).collect();
    expected.sort();
    actual.sort();
    assert_eq!(actual, expected);
}

#[test]
fn a_missing_file_is_the_defaults_and_a_read_never_creates_it() {
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let config = DesktopConfig::load(&paths).unwrap();
    assert_eq!(config, DesktopConfig::default());
    assert_eq!(serde_json::to_value(config.ui.language).unwrap(), "auto");
    assert_eq!(config.ui.theme, "system");
    assert_eq!(
        (config.ui.window_width, config.ui.window_height),
        (1500, 900)
    );
    assert_eq!(config.ui.window_x, None);
    assert!(!paths.desktop_file().exists());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn it_is_not_seeded_from_tui_toml() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("tui.toml"),
        "[ui]\ntheme = \"dusk\"\nlanguage = \"fr\"\n",
    )
    .unwrap();
    let config = DesktopConfig::load(&ConfigPaths::for_dir(dir.path())).unwrap();
    assert_eq!(config.ui.theme, "system");
    assert_eq!(serde_json::to_value(config.ui.language).unwrap(), "auto");
}

#[test]
fn pixel_values_are_clamped_on_load_and_floats_are_accepted() {
    let config = DesktopConfig::from_toml_str(
        "[ui]\nleft_pane_width = 5\nright_pane_width = 99999.4\nwindow_width = 1200.6\nwindow_x = -99999\n\
         [ui.column_widths_px]\nref_w = 1\ngraph_w = 650.2\n",
    )
    .unwrap();
    assert_eq!(config.ui.left_pane_width, 180);
    assert_eq!(config.ui.right_pane_width, 760);
    assert_eq!(config.ui.window_width, 1201);
    assert_eq!(config.ui.window_x, Some(-32_000));
    assert_eq!(config.ui.column_widths_px.ref_w, 64);
    assert_eq!(config.ui.column_widths_px.graph_w, 650);
    assert_eq!(config.ui.column_widths_px.sha_w, 72);
}

#[test]
fn unknown_keys_are_ignored_by_the_loader_and_kept_by_the_writers() {
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    std::fs::write(
        paths.desktop_file(),
        "future = 1\n\n[ui]\nfuture_key = \"x\"\ntheme = \"dusk\"\n\n[future_table]\na = 2\n",
    )
    .unwrap();
    assert_eq!(DesktopConfig::load(&paths).unwrap().ui.theme, "dusk");
    DesktopConfig::set_in_file(&paths, "ui.minimap", "true").unwrap();
    let doc: toml::Value =
        toml::from_str(&std::fs::read_to_string(paths.desktop_file()).unwrap()).unwrap();
    assert_eq!(doc["future"].as_integer(), Some(1));
    assert_eq!(doc["ui"]["future_key"].as_str(), Some("x"));
    assert_eq!(doc["ui"]["theme"].as_str(), Some("dusk"));
    assert_eq!(doc["ui"]["minimap"].as_bool(), Some(true));
    assert_eq!(doc["future_table"]["a"].as_integer(), Some(2));
}

const COMMON: &str = "# keep me\n[general]\nundo_depth = 9\n\n[ui]\ntheme = \"dusk\"\n";
const TUI: &str = "[ui]\nminimap = true\n";

fn with_other_files() -> (tempfile::TempDir, ConfigPaths) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("config.toml"), COMMON).unwrap();
    std::fs::write(dir.path().join("tui.toml"), TUI).unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    (dir, paths)
}

#[test]
fn desktop_writes_never_touch_config_toml_or_tui_toml() {
    let (dir, paths) = with_other_files();
    DesktopConfig::set_in_file(&paths, "ui.theme", "dark").unwrap();
    DesktopConfig::set_in_file(&paths, "ui.window_x", "40").unwrap();
    DesktopConfig::set_list_in_file(&paths, "ui.log_columns_hidden", &["sha".into()]).unwrap();
    DesktopConfig::set_window(&paths, (1300, 800), Some((10, 20)), true).unwrap();
    DesktopConfig::set_panes(&paths, true, false, 300, 400).unwrap();
    DesktopConfig::set_column_widths(&paths, None, DesktopColumnWidths::default()).unwrap();
    DesktopConfig::set_column_widths(&paths, Some("/r"), DesktopColumnWidths::default()).unwrap();
    DesktopConfig::set_keybinding(&paths, "global", "quit", &["Ctrl+Q".into()]).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.path().join("config.toml")).unwrap(),
        COMMON
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("tui.toml")).unwrap(),
        TUI
    );
    // And the other direction: the terminal UI's writers leave desktop.toml alone.
    let before = std::fs::read(paths.desktop_file()).unwrap();
    gitpoulpi_config::set_in_file(&paths.config_file(), "ui.minimap", "false").unwrap();
    gitpoulpi_config::set_in_file(&paths.config_file(), "general.undo_depth", "4").unwrap();
    assert_eq!(std::fs::read(paths.desktop_file()).unwrap(), before);
    // The terminal UI's view is unchanged by desktop values (`tui.toml` owns
    // the theme and says nothing: the default, as the split specifies).
    let tui_view = Config::load(&paths.config_file()).unwrap();
    assert_eq!(tui_view.ui.theme, "system");
    assert_eq!(tui_view.general.undo_depth, 4);
}

#[test]
fn writers_store_sparse_values_and_the_typed_setters_clamp() {
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    DesktopConfig::set_window(&paths, (10, 10), None, false).unwrap();
    DesktopConfig::set_panes(&paths, true, true, 9999, 1).unwrap();
    let c = DesktopConfig::load(&paths).unwrap();
    assert_eq!((c.ui.window_width, c.ui.window_height), (900, 560));
    assert_eq!((c.ui.left_pane_width, c.ui.right_pane_width), (520, 280));
    let doc: toml::Value =
        toml::from_str(&std::fs::read_to_string(paths.desktop_file()).unwrap()).unwrap();
    assert!(
        doc["ui"].get("theme").is_none(),
        "sparse: only what was written"
    );
    assert!(doc["ui"].get("window_x").is_none());

    DesktopConfig::set_window(&paths, (1400, 850), Some((5, -7)), false).unwrap();
    let c = DesktopConfig::load(&paths).unwrap();
    assert_eq!((c.ui.window_x, c.ui.window_y), (Some(5), Some(-7)));
    DesktopConfig::set_window(&paths, (1400, 850), None, false).unwrap();
    assert_eq!(DesktopConfig::load(&paths).unwrap().ui.window_x, None);
}

#[test]
fn column_widths_per_repository_fall_back_to_the_default_and_reset() {
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let own = DesktopColumnWidths {
        ref_w: 9999,
        ..Default::default()
    };
    DesktopConfig::set_column_widths(&paths, Some("/work/a.b"), own).unwrap();
    let c = DesktopConfig::load(&paths).unwrap();
    assert_eq!(c.column_widths_for("/work/a.b").ref_w, 420);
    assert_eq!(c.column_widths_for("/other"), c.ui.column_widths_px);
    DesktopConfig::reset_column_widths(&paths, "/work/a.b").unwrap();
    let c = DesktopConfig::load(&paths).unwrap();
    assert!(c.repos.is_empty());
    let text = std::fs::read_to_string(paths.desktop_file()).unwrap();
    assert!(!text.contains("repos"), "{text}");
}

/// Message's `scroll` width: stored only once sized (`0`, automatic, writes nothing), kept inside its limits.
#[test]
fn the_message_scroll_width_is_written_only_once_sized_and_kept_in_its_limits() {
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    DesktopConfig::set_column_widths(&paths, Some("/work/a"), DesktopColumnWidths::default())
        .unwrap();
    let text = std::fs::read_to_string(paths.desktop_file()).unwrap();
    assert!(!text.contains("message_w"), "{text}");
    let sized = DesktopColumnWidths {
        message_w: 99_999,
        ..Default::default()
    };
    DesktopConfig::set_column_widths(&paths, Some("/work/a"), sized).unwrap();
    let c = DesktopConfig::load(&paths).unwrap();
    assert_eq!(
        c.column_widths_for("/work/a").message_w,
        DesktopColumnWidths::MESSAGE_MAX
    );
    assert_eq!(
        DesktopColumnWidths::clamp_message(3),
        DesktopColumnWidths::MESSAGE_MIN
    );
    assert_eq!(DesktopColumnWidths::clamp_message(0), 0);
}

#[test]
fn the_generic_writer_refuses_bad_values_and_leaves_the_file_alone() {
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    for (key, value) in [
        ("ui.left_pane_width", "5"),
        ("ui.column_widths_px.sha_w", "9"),
        ("ui.window_width", "wide"),
        ("ui.toolbar_position", "sideways"),
        ("ui.no_such_key", "1"),
        ("ui.tui_only_key_mouse_enabled", "true"),
        ("ui.mouse_enabled", "true"),
        ("nothing.else", "1"),
        ("repos.x", "1"),
    ] {
        let err = DesktopConfig::set_in_file(&paths, key, value);
        assert!(err.is_err(), "{key}={value} should be refused");
    }
    assert!(!paths.desktop_file().exists());
    let stored = DesktopConfig::set_in_file(&paths, "ui.left_pane_width", "300").unwrap();
    assert_eq!(stored, serde_json::json!(300));
}

#[test]
fn unset_and_keybinding_resets_drop_the_key_and_emptied_tables() {
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    DesktopConfig::set_in_file(&paths, "ui.minimap", "true").unwrap();
    DesktopConfig::set_keybinding(&paths, "global", "quit", &["Ctrl+Q".into()]).unwrap();
    assert_eq!(
        DesktopConfig::load(&paths)
            .unwrap()
            .keybindings
            .get("global", "quit")
            .unwrap(),
        ["Ctrl+Q"]
    );
    DesktopConfig::reset_keybinding(&paths, "global", "quit").unwrap();
    DesktopConfig::unset_in_file(&paths, "ui.minimap").unwrap();
    let doc: toml::Value =
        toml::from_str(&std::fs::read_to_string(paths.desktop_file()).unwrap()).unwrap();
    assert!(
        doc.get("keybindings").is_none() && doc.get("ui").is_none(),
        "{doc}"
    );
    // Unsetting what is not there is a no-op.
    DesktopConfig::reset_all_keybindings(&paths).unwrap();
}

#[test]
fn two_threads_writing_do_not_lose_each_others_keys() {
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    std::thread::scope(|s| {
        for key in [
            "ui.minimap",
            "ui.ref_tree",
            "ui.diff_word_wrap",
            "ui.image_view",
        ] {
            let paths = &paths;
            s.spawn(move || {
                let value = if key == "ui.ref_tree" || key == "ui.image_view" {
                    "false"
                } else {
                    "true"
                };
                DesktopConfig::set_in_file(paths, key, value).unwrap();
            });
        }
    });
    let c = DesktopConfig::load(&paths).unwrap();
    assert!(c.ui.minimap && c.ui.diff_word_wrap && !c.ui.ref_tree && !c.ui.image_view);
}

#[cfg(unix)]
#[test]
fn a_read_only_directory_reads_fine_and_refuses_writes_with_an_io_error() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
    if std::fs::write(dir.path().join("probe"), "x").is_err() {
        assert_eq!(
            DesktopConfig::load(&paths).unwrap(),
            DesktopConfig::default()
        );
        let err = DesktopConfig::set_in_file(&paths, "ui.minimap", "true").unwrap_err();
        assert!(matches!(err, gitpoulpi_config::Error::Io(_)), "{err:?}");
        assert!(!paths.desktop_file().exists());
    }
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn settings(file: &Path, env: &[(&str, &str)]) -> DesktopSettings {
    let env: Vec<(String, String)> = env
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    DesktopSettings::resolve_from(file, move |name| {
        env.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone())
    })
    .unwrap()
}

#[test]
fn the_environment_beats_the_file_by_the_mechanical_rule() {
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    DesktopConfig::set_in_file(&paths, "ui.minimap", "false").unwrap();
    assert_eq!(
        gitpoulpi_config::env_var_for("desktop.ui.minimap"),
        "GITPOULPI_DESKTOP_UI_MINIMAP"
    );
    let file = paths.desktop_file();
    let plain = settings(&file, &[]);
    assert_eq!(plain.get("desktop.ui.minimap").unwrap(), false);
    assert_eq!(plain.source_of("desktop.ui.minimap"), Source::File);
    assert_eq!(plain.source_of("desktop.ui.ref_tree"), Source::Default);
    let env = settings(&file, &[("GITPOULPI_DESKTOP_UI_MINIMAP", "true")]);
    assert_eq!(env.get("desktop.ui.minimap").unwrap(), true);
    assert_eq!(env.source_of("desktop.ui.minimap"), Source::Env);
    // The terminal UI's variable does not apply to the desktop.
    let tui_var = settings(&file, &[("GITPOULPI_UI_MINIMAP", "true")]);
    assert_eq!(tui_var.get("desktop.ui.minimap").unwrap(), false);
    // A wrong value is an error against the variable the user typed.
    let err = DesktopSettings::resolve_from(&file, |n| {
        (n == "GITPOULPI_DESKTOP_UI_MINIMAP").then(|| "maybe".to_string())
    })
    .unwrap_err();
    assert!(
        err.to_string().contains("GITPOULPI_DESKTOP_UI_MINIMAP"),
        "{err}"
    );
}

mod desktop_look {
    use gitpoulpi_config::installation::{
        desktop_look_value, effective_desktop_look, set_desktop_look_in_file, Identity,
    };
    use gitpoulpi_config::{Config, ConfigPaths, DesktopConfig, DesktopUiConfig};

    fn identity(id: &str) -> Identity {
        Identity {
            id: id.to_string(),
            kind: gitpoulpi_config::Kind::Pinned,
            root: String::new(),
            channel: None,
        }
    }

    #[test]
    fn an_older_entry_keeps_desktop_look_through_the_unknown_field_passthrough() {
        let text = "[installation.settings.a]\nkind = \"dev\"\n[installation.settings.a.desktop_look]\ntheme = \"dusk\"\n";
        let config: Config = toml::from_str(text).unwrap();
        let entry = &config.installation.settings["a"];
        assert_eq!(entry.desktop_look["theme"], "dusk");
        let back = toml::to_string(&config).unwrap();
        assert!(back.contains("desktop_look"), "{back}");
    }

    #[test]
    fn the_primary_follows_desktop_toml_and_others_their_entry_or_the_default() {
        let dir = tempfile::tempdir().unwrap();
        let paths = ConfigPaths::for_dir(dir.path());
        std::fs::write(paths.config_file(), "[installation]\nprimary = \"p\"\n").unwrap();
        let (a, p) = (identity("a"), identity("p"));

        // Nothing stored: the default look.
        let config = Config::load(&paths.config_file()).unwrap();
        let desktop = DesktopConfig::load(&paths).unwrap();
        let default = desktop_look_value(&DesktopUiConfig::default(), "theme");
        assert_eq!(
            effective_desktop_look(&config, &desktop.ui, "a")["theme"],
            default
        );

        // The primary writes desktop.toml, another installation its entry.
        set_desktop_look_in_file(&paths, &p, "theme", "dusk").unwrap();
        set_desktop_look_in_file(&paths, &a, "theme", "dark").unwrap();
        let config = Config::load(&paths.config_file()).unwrap();
        let desktop = DesktopConfig::load(&paths).unwrap();
        assert_eq!(desktop.ui.theme, "dusk");
        assert_eq!(
            effective_desktop_look(&config, &desktop.ui, "p")["theme"],
            "dusk"
        );
        assert_eq!(
            effective_desktop_look(&config, &desktop.ui, "a")["theme"],
            "dark"
        );
        // Another installation does not follow the primary's desktop.toml.
        assert_eq!(
            effective_desktop_look(&config, &desktop.ui, "z")["theme"],
            default
        );
        // The terminal UI's look is untouched by any of it.
        assert_eq!(config.installation.settings["a"].look.len(), 0);
        assert_eq!(config.ui.theme, "system");
        assert!(set_desktop_look_in_file(&paths, &a, "minimap", "true").is_err());
        assert!(set_desktop_look_in_file(&paths, &a, "theme", "").is_ok());
    }
}

#[test]
fn the_commit_column_keys_round_trip_clamp_and_refuse() {
    use gitpoulpi_config::{CommitColumnMode, CommitColumnPref};
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let d = DesktopConfig::default();
    assert_eq!(d.ui.commit_column, CommitColumnPref::Auto);
    assert_eq!(d.ui.commit_column_mode, CommitColumnMode::File);
    assert!(d.ui.commit_column_widths_px.is_empty());

    DesktopConfig::set_in_file(&paths, "ui.commit_column", "off").unwrap();
    DesktopConfig::set_in_file(&paths, "ui.commit_column_mode", "all").unwrap();
    let c = DesktopConfig::load(&paths).unwrap();
    assert_eq!(c.ui.commit_column, CommitColumnPref::Off);
    assert_eq!(c.ui.commit_column_mode, CommitColumnMode::All);
    assert!(DesktopConfig::set_in_file(&paths, "ui.commit_column", "sometimes").is_err());

    let c = DesktopConfig::from_toml_str(
        "[ui.commit_column_widths_px]\nauthor = 3\nsha = 99999\nbogus = 100\nmessage = 240.4\n",
    )
    .unwrap();
    let w = &c.ui.commit_column_widths_px;
    assert_eq!(w.get("author"), Some(&24));
    assert_eq!(w.get("sha"), Some(&800));
    assert_eq!(w.get("message"), Some(&240));
    assert!(!w.contains_key("bogus"));
    assert!(gitpoulpi_config::desktop_ui_file::key_is_implemented(
        "desktop.ui.commit_column_mode"
    ));
}

#[test]
fn the_menu_bar_key_round_trips_and_refuses() {
    use gitpoulpi_config::MenuBarPref;
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    assert_eq!(DesktopConfig::default().ui.menu_bar, MenuBarPref::Auto);
    DesktopConfig::set_in_file(&paths, "ui.menu_bar", "always").unwrap();
    let c = DesktopConfig::load(&paths).unwrap();
    assert_eq!(c.ui.menu_bar, MenuBarPref::Always);
    assert_eq!(c.get("ui.menu_bar").unwrap(), "always");
    DesktopConfig::set_in_file(&paths, "ui.menu_bar", "never").unwrap();
    assert_eq!(
        DesktopConfig::load(&paths).unwrap().ui.menu_bar,
        MenuBarPref::Never
    );
    assert!(DesktopConfig::set_in_file(&paths, "ui.menu_bar", "sometimes").is_err());
    assert!(gitpoulpi_config::desktop_ui_file::key_is_implemented(
        "desktop.ui.menu_bar"
    ));
}

#[test]
fn the_font_keys_round_trip_and_a_missing_key_is_the_default() {
    use gitpoulpi_config::{FontArea, FontWeightPref};
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let d = DesktopConfig::default();
    assert_eq!(d.ui.area_font(FontArea::Log).size, 13);
    assert_eq!(
        d.ui.area_font(FontArea::Log).weight,
        FontWeightPref::Regular
    );
    assert_eq!(d.ui.area_font(FontArea::Code).family, "");
    DesktopConfig::set_in_file(&paths, "ui.font_log_family", "JetBrains Mono").unwrap();
    DesktopConfig::set_in_file(&paths, "ui.font_log_size", "15").unwrap();
    DesktopConfig::set_in_file(&paths, "ui.font_log_weight", "semibold").unwrap();
    let raw = std::fs::read_to_string(paths.desktop_file()).unwrap();
    assert!(raw.contains("font_log_size = 15"), "{raw}");
    assert!(
        !raw.contains("font_code"),
        "only the keys written are stored: {raw}"
    );
    let c = DesktopConfig::load(&paths).unwrap();
    let log = c.ui.area_font(FontArea::Log);
    assert_eq!(
        (log.family.as_str(), log.size, log.weight),
        ("JetBrains Mono", 15, FontWeightPref::Semibold)
    );
    assert_eq!(c.get("ui.font_log_weight").unwrap(), "semibold");
    assert_eq!(
        c.ui.area_font(FontArea::Code),
        d.ui.area_font(FontArea::Code)
    );
    assert!(gitpoulpi_config::desktop_ui_file::key_is_implemented(
        "desktop.ui.font_code_size"
    ));
}

#[test]
fn bad_font_values_fall_back_to_the_default_on_load_and_are_refused_by_the_writer() {
    use gitpoulpi_config::{FontArea, FontWeightPref};
    let c = DesktopConfig::from_toml_str(
        "[ui]\nzoom_percent = 120\nfont_log_size = 99\nfont_log_weight = \"heavy\"\n\
         font_log_family = \"   \"\nfont_code_size = \"big\"\nfont_details_weight = 7\n\
         font_sidebar_family = \"Line\\nBreak\"\n",
    )
    .expect("bad font values never break the file");
    assert_eq!(c.ui.zoom_percent, 120, "the rest of the file is kept");
    let log = c.ui.area_font(FontArea::Log);
    assert_eq!((log.size, log.weight), (13, FontWeightPref::Regular));
    assert_eq!(log.family, "");
    assert_eq!(c.ui.area_font(FontArea::Code).size, 12);
    assert_eq!(
        c.ui.area_font(FontArea::Details).weight,
        FontWeightPref::Regular
    );
    assert_eq!(c.ui.area_font(FontArea::Sidebar).family, "");
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    assert!(DesktopConfig::set_in_file(&paths, "ui.font_log_size", "99").is_err());
    assert!(DesktopConfig::set_in_file(&paths, "ui.font_log_size", "big").is_err());
    assert!(DesktopConfig::set_in_file(&paths, "ui.font_log_weight", "heavy").is_err());
    assert!(!paths.desktop_file().exists(), "nothing was written");
}

#[test]
fn the_desktop_defaults_avatars_to_the_graph_and_the_terminal_stays_off() {
    use gitpoulpi_config::{AvatarPlacement, UiConfig};
    let empty: DesktopConfig = toml::from_str("").unwrap();
    assert_eq!(empty.ui.avatars, Some(AvatarPlacement::Graph));
    assert_eq!(
        DesktopUiConfig::default().avatars,
        Some(AvatarPlacement::Graph)
    );
    // The terminal UI's default is untouched.
    assert_eq!(UiConfig::default().avatar_placement(), AvatarPlacement::Off);
    assert_eq!(UiConfig::default().avatars, None);
    assert!(!UiConfig::default().show_avatars);
    let tui: Config = toml::from_str("").unwrap();
    assert_eq!(tui.ui.avatar_placement(), AvatarPlacement::Off);
    // Explicit values keep working.
    for (text, want) in [
        ("off", AvatarPlacement::Off),
        ("author", AvatarPlacement::Author),
        ("both", AvatarPlacement::Both),
    ] {
        let c: DesktopConfig = toml::from_str(&format!("[ui]\navatars = \"{text}\"\n")).unwrap();
        assert_eq!(c.ui.avatars, Some(want));
    }
}

/// The desktop has no "Column resizing" setting any more (it always draws the line): a `desktop.toml` an
/// older build wrote with the key still loads, the value is ignored and never written back, and the key is
/// the terminal UI's alone.
#[test]
fn an_old_desktop_toml_with_column_resizing_still_loads_and_the_key_is_terminal_only() {
    let raw = "[ui]\ntheme = \"dusk\"\ncolumn_resize = \"header\"\n";
    let config = DesktopConfig::from_toml_str(raw).expect("an old file still loads");
    assert_eq!(config.ui.theme, "dusk");
    let written = toml::to_string(&config).unwrap();
    assert!(!written.contains("column_resize"), "{written}");
    assert!(!json_keys(&DesktopUiConfig::default()).contains(&"column_resize".to_string()));
    assert_eq!(
        KEY_HOME.iter().find(|(k, _)| *k == "ui.column_resize"),
        Some(&("ui.column_resize", Home::Tui))
    );
}

/// The desktop's `desktop.toml` migrates the old WS meaning like the
/// terminal UI's file: an explicit `false` (hide whitespace-only changes) is
/// Ignore whitespace, glyphs stay off; the new key wins; the old variable too.
#[test]
fn the_old_whitespace_toggle_migrates_in_desktop_toml() {
    let c = DesktopConfig::from_toml_str("[ui]\ndiff_show_whitespace = false\n").unwrap();
    assert!(c.ui.diff_ignore_whitespace && !c.ui.diff_whitespace_glyphs);
    let c = DesktopConfig::from_toml_str("[ui]\ndiff_show_whitespace = true\n").unwrap();
    assert!(!c.ui.diff_ignore_whitespace && !c.ui.diff_whitespace_glyphs);
    let c = DesktopConfig::from_toml_str(
        "[ui]\ndiff_show_whitespace = false\ndiff_ignore_whitespace = false\n",
    )
    .unwrap();
    assert!(!c.ui.diff_ignore_whitespace);
    let d = DesktopConfig::default();
    assert!(!d.ui.diff_ignore_whitespace && !d.ui.diff_whitespace_glyphs);

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("desktop.toml");
    let s = DesktopSettings::resolve_from(&file, |name| {
        (name == "GITPOULPI_DESKTOP_UI_DIFF_SHOW_WHITESPACE").then(|| "false".to_string())
    })
    .unwrap();
    assert!(s.config().ui.diff_ignore_whitespace);
    assert_eq!(
        s.source_of("desktop.ui.diff_ignore_whitespace"),
        Source::Env
    );
}
