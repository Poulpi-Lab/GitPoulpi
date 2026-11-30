//! The desktop-only Settings rows: written to `desktop.toml`, never offered by
//! the terminal UI's rows.

use gitpoulpi_app::settings::desktop_only::desktop_only_rows;
use gitpoulpi_app::settings::{rows_for, Interface};
use gitpoulpi_config::{DesktopConfig, MenuBarPref, DESKTOP_ONLY_KEYS};

#[test]
fn desktop_only_rows_target_desktop_keys_and_stay_out_of_the_shared_rows() {
    let rows = desktop_only_rows(MenuBarPref::Always, 100);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].key, "desktop.ui.zoom_percent");
    assert!(DESKTOP_ONLY_KEYS.contains(&rows[1].id));
    let menu = &rows[0];
    assert_eq!(menu.id, "menu_bar");
    assert_eq!(menu.key, "desktop.ui.menu_bar");
    assert!(DESKTOP_ONLY_KEYS.contains(&menu.id));
    DesktopConfig::default()
        .get(menu.key.strip_prefix("desktop.").unwrap())
        .unwrap();
    assert_eq!(menu.row.option_label("auto"), "Auto (Alt or F10)");
    assert_eq!(menu.row.option_label("always"), "Always visible");
    for iface in [Interface::Tui, Interface::Desktop] {
        assert!(rows_for(iface)
            .iter()
            .all(|r| r.row.key != "ui.menu_bar" && r.row.key != "ui.zoom_percent"));
    }
}
