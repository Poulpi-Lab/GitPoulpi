//! `git.lfs_enabled` of `config.toml` is the global default of the LFS surfaces (the toolbar button, the
//! banners, the file menus) on the desktop as in the terminal UI, which installs it at start-up. One test in
//! its own file: the default is process-wide.

use crate::tabs_common;

use gpui_kit::TestAppContext;
use tabs_common::*;

#[gpui_kit::test]
fn the_global_lfs_setting_is_installed_when_the_window_starts(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo_with(1);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("config.toml"),
        "[git]\nlfs_enabled = false\n",
    )
    .unwrap();
    let _w = open_on_in(cx, repo.root(), dir);
    assert!(
        !gitpoulpi_link::lfs_ui::resolved_enabled(repo.root()),
        "the config's `git.lfs_enabled = false` turns the LFS surfaces off for a repository with no choice of its own"
    );
}
