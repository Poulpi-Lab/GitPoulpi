//! Settings the desktop showed but never acted on, each checked for its effect on the real window as the
//! terminal UI has it: the ghost ref of a hovered commit (`ui.graph_ghost_ref`), the ref-to-commit
//! connector (`ui.ref_connector`), stash rows (`ui.graph_show_stashes`), a click on a ref revealing it in
//! the Log (`ui.reveal_on_ref_click`), the pull/merge request wording (`ui.pr_terminology`) and the
//! settings the daemon client reads (`general.auto_prune`, `general.auto_prune_tags`,
//! `general.delete_orig_files_after_merge`, `ui.image_view_max_mib`). Values are written to the files
//! as an edit from outside would, before the window opens or while it runs (`PrefsStore::check`).

use std::path::Path;
use std::time::Duration;

use crate::gesture_common::refs_row_centre;
use crate::log_audit_common::*;
use gitpoulpi_config::{ConfigPaths, DesktopConfig};
use gitpoulpi_desktop::panels::log::tips;
use gitpoulpi_desktop::panels::refs::SectionKind;
use gitpoulpi_desktop::prefs::PrefsStore;
use gpui_kit::TestAppContext;

fn prefs_with(desktop: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    let path = dir.path().to_path_buf();
    std::mem::forget(dir);
    let paths = ConfigPaths::for_dir(&path);
    for (k, v) in desktop {
        DesktopConfig::set_in_file(&paths, k, v).unwrap();
    }
    path
}

fn set_desktop(cx: &mut TestAppContext, prefs: &Path, key: &str, value: &str) {
    DesktopConfig::set_in_file(&ConfigPaths::for_dir(prefs), key, value).unwrap();
    cx.update(PrefsStore::check);
}

fn set_common(cx: &mut TestAppContext, prefs: &Path, key: &str, value: &str) {
    gitpoulpi_config::set_in_file(&ConfigPaths::for_dir(prefs).config_file(), key, value).unwrap();
    cx.update(PrefsStore::check);
}

/// Rests the pointer at `at` long enough for a tooltip to come.
fn rest(cx: &mut TestAppContext, win: &mut Win, at: gpui_kit::Point<gpui_kit::Pixels>) {
    win.v.simulate_mouse_move(at, None, NO_MODS);
    redraw(cx, win);
    for _ in 0..2 {
        cx.executor().advance_clock(Duration::from_millis(900));
        redraw(cx, win);
    }
}

// The fixture: rows 0 "add b" (main, side), 1 "add a" (v1), 2 the initial commit (no ref of its own).

#[gpui_kit::test]
fn a_commit_without_a_ref_shows_its_branch_as_a_ghost_pill_with_its_tooltip(
    cx: &mut TestAppContext,
) {
    // The last tooltip shown is process-wide: no other window may show one meanwhile.
    gitpoulpi_desktop::process_lock::exclusive();
    let mut win = open_drawn(cx, small_repo(), 3);
    // The pointer on the row (the terminal UI's rule: only the hover shows the ghost).
    let on_row = message_point(&mut win, 2);
    win.v.simulate_mouse_move(on_row, None, NO_MODS);
    redraw(cx, &mut win);
    assert!(
        on_screen(&mut win, "log-ghost-2"),
        "the initial commit has no ref: its ghost pill shows on the hovered row"
    );
    assert!(
        !on_screen(&mut win, "log-ghost-0"),
        "a commit with its own pill has no ghost"
    );
    tips::forget_last();
    let at = bounds(&mut win, "log-ghost-2").center();
    rest(cx, &mut win, at);
    assert_eq!(
        tips::last_shown().as_deref(),
        Some(gitpoulpi_i18n::msg::tooltip::ghost_local("main").as_str()),
        "hovering the ghost names the branch and its kind"
    );
}

#[gpui_kit::test]
fn the_ghost_ref_setting_off_draws_no_ghost(cx: &mut TestAppContext) {
    let prefs = prefs_with(&[("ui.graph_ghost_ref", "false")]);
    let mut win = open_drawn_in(cx, small_repo(), 3, prefs);
    let at = row_center(&mut win, 2);
    rest(cx, &mut win, at);
    assert!(!on_screen(&mut win, "log-ghost-2"));
}

#[gpui_kit::test]
fn the_ref_connector_follows_its_setting_live(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, small_repo(), 3);
    assert!(
        on_screen(&mut win, "log-ref-link-0"),
        "the pill of row 0 is joined to its node"
    );
    let prefs = win.prefs.clone();
    set_desktop(cx, &prefs, "ui.ref_connector", "false");
    redraw(cx, &mut win);
    assert!(
        !on_screen(&mut win, "log-ref-link-0"),
        "no connector once the setting is off"
    );
}

#[gpui_kit::test]
fn stash_rows_follow_their_setting_live(cx: &mut TestAppContext) {
    let repo = small_repo();
    std::fs::write(repo.root().join("a.txt"), "changed\n").unwrap();
    repo.git(&["stash", "push", "-m", "parked"]);
    let mut win = open_drawn(cx, repo, 4);
    let stash_row = |cx: &mut TestAppContext, win: &Win| {
        win.ws.read_with(cx, |ws, cx| ws.log.read(cx).stash_row())
    };
    crate::commit_ops_common::wait_until(cx, "the stash row", |cx| stash_row(cx, &win).is_some());
    let prefs = win.prefs.clone();
    set_desktop(cx, &prefs, "ui.graph_show_stashes", "false");
    crate::commit_ops_common::wait_until(cx, "the stash row to go", |cx| {
        stash_row(cx, &win).is_none()
    });
    redraw(cx, &mut win);
    assert_eq!(
        win.ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()),
        3,
        "the three commits, no stash row"
    );
}

#[gpui_kit::test]
fn a_click_on_a_ref_reveals_its_commit_without_moving_the_selection(cx: &mut TestAppContext) {
    let repo = long_repo(60);
    repo.git(&["branch", "old", "HEAD~50"]);
    let mut win = open_drawn(cx, repo, 40);
    let before = selected(cx, &win);
    let old = crate::commit_ops_common::oid(&win.repo, "old");
    let old_row = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).row_of(old))
        .expect("the branch's commit is loaded");
    let at = refs_row_centre(cx, win.window, &win.ws, SectionKind::Local, "old");
    click_at(cx, &mut win, at, NO_MODS);
    assert_eq!(
        win.ws.read_with(cx, |ws, cx| ws.log.read(cx).flashing()),
        Some(old_row),
        "the branch's row flashes"
    );
    assert!(
        on_screen(&mut win, &format!("log-flash-{old_row}")),
        "and is scrolled into view"
    );
    assert_eq!(selected(cx, &win), before, "the selection stays");
    // The flash ends on its own.
    cx.executor().advance_clock(Duration::from_millis(1600));
    redraw(cx, &mut win);
    assert_eq!(
        win.ws.read_with(cx, |ws, cx| ws.log.read(cx).flashing()),
        None
    );
    // Off: a click only selects the row in the Refs pane.
    let prefs = win.prefs.clone();
    set_desktop(cx, &prefs, "ui.reveal_on_ref_click", "false");
    redraw(cx, &mut win);
    let at = refs_row_centre(cx, win.window, &win.ws, SectionKind::Local, "old");
    click_at(cx, &mut win, at, NO_MODS);
    assert_eq!(
        win.ws.read_with(cx, |ws, cx| ws.log.read(cx).flashing()),
        None,
        "no reveal with the setting off"
    );
}

#[gpui_kit::test]
fn the_request_wording_follows_pr_terminology(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::hosting_ui::PULLS_TITLE;
    // The catalogs' host terms are process-wide: no other window may install its own meanwhile.
    gitpoulpi_desktop::process_lock::exclusive();
    let prefs = prefs_with(&[("ui.pr_terminology", "merge_request")]);
    let mut win = open_drawn_in(cx, small_repo(), 3, prefs);
    assert_eq!(PULLS_TITLE.get(), "MERGE REQUESTS");
    assert!(cx.update(|_| gitpoulpi_desktop::terminology::is_merge()));
    let prefs = win.prefs.clone();
    set_desktop(cx, &prefs, "ui.pr_terminology", "pull_request");
    redraw(cx, &mut win);
    assert_eq!(PULLS_TITLE.get(), "PULL REQUESTS");
}

#[gpui_kit::test]
fn the_daemon_client_settings_are_published(cx: &mut TestAppContext) {
    use gitpoulpi_link::live_settings as live;
    // Process-wide values: no other window may install its own meanwhile.
    gitpoulpi_desktop::process_lock::exclusive();
    let mut win = open_drawn(cx, small_repo(), 3);
    let prefs = win.prefs.clone();
    set_common(cx, &prefs, "general.auto_prune", "false");
    set_common(cx, &prefs, "general.auto_prune_tags", "true");
    set_common(cx, &prefs, "general.delete_orig_files_after_merge", "true");
    set_desktop(cx, &prefs, "ui.image_view_max_mib", "7");
    redraw(cx, &mut win);
    let opts = live::fetch_options();
    let (prune, tags, orig, max) = (
        opts.prune,
        opts.prune_tags,
        live::delete_orig_after_merge(),
        live::image_view_max_bytes(),
    );
    // Back to the defaults before asserting: other tests of this binary fetch too.
    set_common(cx, &prefs, "general.auto_prune", "true");
    set_common(cx, &prefs, "general.auto_prune_tags", "false");
    set_common(cx, &prefs, "general.delete_orig_files_after_merge", "false");
    set_desktop(cx, &prefs, "ui.image_view_max_mib", "32");
    redraw(cx, &mut win);
    assert!(!prune, "general.auto_prune reaches the fetches");
    assert!(tags, "general.auto_prune_tags too");
    assert!(
        orig,
        "general.delete_orig_files_after_merge reaches the merge"
    );
    assert_eq!(
        max,
        7 * 1024 * 1024,
        "ui.image_view_max_mib caps the image read"
    );
}

#[gpui_kit::test]
fn the_post_quantum_row_is_a_switch_on_the_sync_page_and_reaches_the_https_transports(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_app::settings::{Control, Page};
    // The switch is process-wide: no other window may install its own meanwhile.
    gitpoulpi_desktop::process_lock::exclusive();
    let mut win = open_drawn(cx, small_repo(), 3);
    let prefs = win.prefs.clone();
    let row_on = |cx: &mut TestAppContext| {
        let pages = cx.update(|cx| gitpoulpi_desktop::settings::model::pages(PrefsStore::get(cx)));
        pages
            .iter()
            .find(|p| p.page == Page::Sync)
            .and_then(|p| {
                p.items
                    .iter()
                    .find(|i| i.key.as_deref() == Some("general.post_quantum_tls"))
            })
            .map(|i| matches!(i.row.control, Control::Toggle(true)))
    };
    assert_eq!(row_on(cx), Some(true), "on by default, on the Sync page");
    assert!(gitpoulpi_hosting::post_quantum_tls());
    set_common(cx, &prefs, "general.post_quantum_tls", "false");
    redraw(cx, &mut win);
    let (off, row_off) = (gitpoulpi_hosting::post_quantum_tls(), row_on(cx));
    // Back to the default before asserting: other tests of this binary open connections too.
    set_common(cx, &prefs, "general.post_quantum_tls", "true");
    redraw(cx, &mut win);
    assert!(!off, "general.post_quantum_tls reaches the transports");
    assert_eq!(row_off, Some(false), "the row follows the file");
    assert!(gitpoulpi_hosting::post_quantum_tls());
}

#[gpui_kit::test]
fn push_behavior_ask_opens_the_push_dropdown_instead_of_pushing(cx: &mut TestAppContext) {
    let repo = small_repo();
    let remote = gitpoulpi_testkit::process_tempdir().unwrap();
    let remote_path = remote.path().to_string_lossy().to_string();
    repo.git(&["init", "-q", "--bare", &remote_path]);
    repo.git(&["remote", "add", "origin", &remote_path]);
    let prefs = prefs_with(&[]);
    gitpoulpi_config::set_in_file(
        &ConfigPaths::for_dir(&prefs).config_file(),
        "git.push_behavior",
        "ask",
    )
    .unwrap();
    let mut win = open_drawn_in(cx, repo, 3, prefs);
    assert!(!on_screen(&mut win, "tb-push-row-0"));
    let at = bounds(&mut win, "tb-push").center();
    click_at(cx, &mut win, at, NO_MODS);
    assert!(
        on_screen(&mut win, "tb-push-row-0"),
        "the Push button opens its dropdown with `git.push_behavior = ask`"
    );
    assert_eq!(
        win.repo
            .try_git(&["ls-remote", "origin"])
            .unwrap_or_default(),
        "",
        "nothing was pushed"
    );
}
