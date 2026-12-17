//! Headless tests of the workbench's analysis tabs on the real main window: Secrets (scan, tick, "Remove from
//! history" adds one rule), Size (F7 analyses, a ticked row becomes a removal rule) and Identities (the palette
//! row lists the names, "Merge into..." writes `.mailmap` as one undo entry). Fixture repositories and a
//! temporary config directory; no network, no visible window.

#![cfg(feature = "history-rewrite")]

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_app::rewrite_analysis::secrets::is_id_rule;
use gitpoulpi_core::domain::rewrite::RuleKind;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::history::rewrite::{PlanState, RewriteView, Tab};
use gitpoulpi_i18n::msg::{rewrite_identities as m, rewrite_secrets as s, rewrite_size as z};
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

const TOKEN: &str = "ghp_a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8";

fn repo() -> FixtureRepo {
    gitpoulpi_testkit::isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("config.txt", &format!("token = {TOKEN}\n"), "add a config")
        .unwrap()
        .commit_file("big.bin", &"x".repeat(50_000), "add a big file")
        .unwrap()
        .build();
    repo.git(&[
        "-c",
        "user.name=Bob",
        "-c",
        "user.email=bob@example.org",
        "commit",
        "--allow-empty",
        "-m",
        "by bob",
    ]);
    repo
}

fn view(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Entity<RewriteView> {
    ws.read_with(cx, |ws, _| ws.rewrite_view().cloned())
        .expect("the workbench is open")
}

fn with_view<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    f: impl FnOnce(&mut RewriteView, &mut gpui_kit::Window, &mut gpui_kit::Context<RewriteView>) -> R,
) -> R {
    let v = view(cx, ws);
    let out = cx
        .update_window(window, |_, w, cx| v.update(cx, |v, cx| f(v, w, cx)))
        .unwrap();
    cx.run_until_parked();
    out
}

#[gpui_kit::test]
fn the_secrets_tab_scans_and_a_removal_adds_one_rule(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "git_prefix.rewrite_workbench");
    with_view(cx, window, &ws, |v, _, cx| v.set_tab(Tab::Secrets, cx));
    // Removing before any scan says to tick something and adds nothing.
    with_view(cx, window, &ws, |v, w, cx| v.remove_findings(w, cx));
    let notice = view(cx, &ws).read_with(cx, |v, _| v.notice().map(|n| (n.text.clone(), n.error)));
    assert_eq!(notice, Some((s::NONE_TICKED.get().to_string(), true)));
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.recipe().rules.len()),
        0
    );

    with_view(cx, window, &ws, |v, _, cx| v.start_scan(cx));
    wait_until(cx, "the scan", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.secrets().result.is_some())
    });
    let found = view(cx, &ws).read_with(cx, |v, _| v.secrets().len());
    assert!(found >= 1, "the token is found");
    // Untick all, then none is removed; tick one by its row and remove.
    with_view(cx, window, &ws, |v, _, cx| v.tick_all(false, cx));
    with_view(cx, window, &ws, |v, w, cx| v.remove_findings(w, cx));
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.recipe().rules.len()),
        0
    );
    with_view(cx, window, &ws, |v, _, cx| v.toggle_row(0, cx));
    with_view(cx, window, &ws, |v, w, cx| v.remove_findings(w, cx));
    let rules = view(cx, &ws).read_with(cx, |v, _| v.recipe().rules.clone());
    assert_eq!(rules.len(), 1);
    assert!(is_id_rule(&rules[0]));
    // A second removal extends that rule instead of adding another.
    with_view(cx, window, &ws, |v, w, cx| v.remove_findings(w, cx));
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.recipe().rules.len()),
        1
    );
    // The rule previews: one commit rewrites the token away.
    press(cx, window, "f5");
    wait_until(cx, "the preview", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.plan_state() == PlanState::Current)
    });
}

#[gpui_kit::test]
fn f7_analyses_the_sizes_and_a_ticked_file_becomes_a_removal_rule(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "git_prefix.rewrite_workbench");
    run(cx, window, "rewrite.analyze");
    assert_eq!(view(cx, &ws).read_with(cx, |v, _| v.tab()), Tab::Size);
    wait_until(cx, "the analysis", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.size().result.is_some())
    });
    // Nothing ticked: refused with the reason.
    with_view(cx, window, &ws, |v, w, cx| v.remove_ticked_paths(w, cx));
    let notice = view(cx, &ws).read_with(cx, |v, _| v.notice().map(|n| n.text.clone()));
    assert_eq!(notice.as_deref(), Some(z::NONE_TICKED.get()));
    // The keys: the list has them once the tab is on screen; space ticks the row under the cursor.
    press(cx, window, "space");
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.size().ticked_count()),
        1
    );
    press(cx, window, "r");
    let rule = view(cx, &ws).read_with(cx, |v, _| v.current_rule().map(|r| r.kind.clone()));
    assert!(
        matches!(rule, Some(RuleKind::RemovePaths { .. })),
        "{rule:?}"
    );
    // Asking again does not repeat the path.
    with_view(cx, window, &ws, |v, w, cx| v.remove_ticked_paths(w, cx));
    assert_eq!(
        view(cx, &ws).read_with(cx, |v, _| v.recipe().rules.len()),
        1
    );
}

#[gpui_kit::test]
fn the_identities_row_lists_the_names_and_a_merge_is_one_undo_entry(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "palette.rewrite_identities");
    assert_eq!(view(cx, &ws).read_with(cx, |v, _| v.tab()), Tab::Identities);
    wait_until(cx, "the identities", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.identities().loaded.is_some())
    });
    let rows = view(cx, &ws).read_with(cx, |v, _| v.identities().rows().len());
    assert!(rows >= 2, "two names wrote commits: {rows}");
    // One ticked is not enough to merge.
    with_view(cx, window, &ws, |v, _, cx| v.toggle_row(0, cx));
    with_view(cx, window, &ws, |v, _, cx| v.open_merge_pick(cx));
    assert!(!dialog_open(cx, window));
    with_view(cx, window, &ws, |v, _, cx| v.tick_all(true, cx));
    with_view(cx, window, &ws, |v, _, cx| v.open_merge_pick(cx));
    assert!(
        dialog_open(cx, window),
        "the dialog picks the identity to keep"
    );
    answer(cx, window, 0);
    wait_until(cx, "the .mailmap", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.identities().done.is_some())
    });
    let mailmap = repo.root().join(".mailmap");
    assert!(mailmap.exists(), "{}", m::MERGED_NONE.get());
    undo(cx, window, &ws);
    wait_until(cx, "undo", |_| !mailmap.exists());
}

/// A click on a preview tab moves the keyboard to the preview pane, whichever tab it is (the terminal's
/// `RewriteHit::Tab`), where the keys of the rules had it before.
#[gpui_kit::test]
fn a_click_on_a_preview_tab_puts_the_keyboard_on_the_preview_pane(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "git_prefix.rewrite_workbench");
    assert!(!view(cx, &ws).read_with(cx, |v, _| v.keys_in_preview()));
    let at = crate::gesture_common::centre(cx, window, "rewrite-tab-1");
    crate::gesture_common::click_at(cx, window, at, Default::default());
    assert_eq!(view(cx, &ws).read_with(cx, |v, _| v.tab()), Tab::Commits);
    assert!(
        view(cx, &ws).read_with(cx, |v, _| v.keys_in_preview()),
        "the keys follow the click, on a tab that is no analysis too"
    );
    assert!(!view(cx, &ws).read_with(cx, |v, _| v.refused()));
}

/// Whether a fill of `color` covers most of the element drawn under `sel` (its button face).
fn filled_with(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    sel: &str,
    color: gpui_kit::Hsla,
) -> bool {
    use crate::gesture_common::{bounds, fills, within};
    let b = bounds(cx, window, sel);
    let near = |a: gpui_kit::Hsla| {
        (a.h - color.h).abs() < 0.01 && (a.s - color.s).abs() < 0.01 && (a.l - color.l).abs() < 0.01
    };
    fills(cx, window)
        .iter()
        .any(|p| near(p.color) && within(&p.bounds, &b) && p.bounds.size.width > b.size.width * 0.8)
}

/// The Secrets tab as the terminal UI draws it: the scan button is a primary button (filled with the
/// accent) until a scan ran; after a click on it, the finding under the cursor (its path in bold, then its
/// commits) and the actions sit at the bottom of the preview pane, under the list.
#[gpui_kit::test]
fn the_secrets_tab_lights_its_scan_button_and_keeps_the_actions_at_the_bottom(
    cx: &mut TestAppContext,
) {
    use crate::gesture_common::{bounds, centre, click_at, drawn, window_skin};
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "git_prefix.rewrite_workbench");
    let at = centre(
        cx,
        window,
        &format!("rewrite-tab-{}", Tab::Secrets as usize),
    );
    click_at(cx, window, at, Default::default());
    assert_eq!(view(cx, &ws).read_with(cx, |v, _| v.tab()), Tab::Secrets);
    let skin = window_skin(cx);
    assert!(
        filled_with(cx, window, "rewrite-analysis-run", skin.accent),
        "the scan button is filled with the accent"
    );
    let at = centre(cx, window, "rewrite-analysis-run");
    click_at(cx, window, at, Default::default());
    wait_until(cx, "the scan", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.secrets().result.is_some())
    });
    assert!(drawn(cx, window, "rewrite-detail-head"), "the path in bold");
    // A plain button is a filled cell too (the terminal UI's `ui.button`), no frame.
    assert!(
        filled_with(cx, window, "rewrite-tick-all", skin.button),
        "Check all is filled"
    );
    let pane = bounds(cx, window, "rewrite-preview-body");
    let remove = bounds(cx, window, "rewrite-secrets-remove");
    let head = bounds(cx, window, "rewrite-detail-head");
    assert!(
        pane.bottom() - remove.bottom() < gpui_kit::px(12.0),
        "the actions close the pane: {remove:?} in {pane:?}"
    );
    assert!(head.top() < remove.top() && head.top() > pane.top() + pane.size.height / 2.0);
}

/// While a scan runs, its progress stands right of the preview's tabs (the terminal UI's bar and
/// "<what>: done / total"), not in the tab's body; it goes when the scan ends.
#[gpui_kit::test]
fn a_running_scan_shows_its_progress_beside_the_tabs(cx: &mut TestAppContext) {
    use crate::gesture_common::drawn;
    let repo = repo();
    // Enough file versions that the scan is still running while the window draws.
    let dir = repo.root().join("many");
    std::fs::create_dir_all(&dir).unwrap();
    for i in 0..4000 {
        std::fs::write(
            dir.join(format!("f{i}.txt")),
            format!("line {i}\n").repeat(40),
        )
        .unwrap();
    }
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "many files"]);
    let (window, ws) = open_log(cx, &repo, 5);
    run(cx, window, "git_prefix.rewrite_workbench");
    with_view(cx, window, &ws, |v, _, cx| v.set_tab(Tab::Secrets, cx));
    let v = view(cx, &ws);
    cx.update_window(window, |_, _, cx| v.update(cx, |v, cx| v.start_scan(cx)))
        .unwrap();
    assert!(view(cx, &ws).read_with(cx, |v, _| v.scanning()));
    {
        let shown = drawn(cx, window, "rewrite-progress");
        let still = view(cx, &ws).read_with(cx, |v, _| v.scanning());
        assert!(shown || !still, "the bar while scanning");
    }
    // Where the bar sits, read while it is drawn (a scan that ended before the frame has no bar to place).
    let tab_sel: &'static str =
        Box::leak(format!("rewrite-tab-{}", Tab::Size as usize).into_boxed_str());
    let placed = {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.debug_bounds("rewrite-progress")
            .zip(v.debug_bounds(tab_sel))
    };
    if let Some((strip, tab)) = placed {
        assert!(strip.left() > tab.right(), "right of the tabs: {strip:?}");
        assert!((strip.center().y - tab.center().y).abs() < gpui_kit::px(4.0));
    }
    wait_until(cx, "the scan", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.secrets().result.is_some())
    });
    assert!(!drawn(cx, window, "rewrite-progress"));
}

/// The Size tab after an analysis: the detail of the row under the cursor and the actions at the bottom of
/// the preview pane, as in the terminal UI.
#[gpui_kit::test]
fn the_size_tab_keeps_its_detail_and_actions_at_the_bottom(cx: &mut TestAppContext) {
    use crate::gesture_common::{bounds, centre, click_at, drawn};
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 4);
    run(cx, window, "git_prefix.rewrite_workbench");
    let at = centre(cx, window, &format!("rewrite-tab-{}", Tab::Size as usize));
    click_at(cx, window, at, Default::default());
    let at = centre(cx, window, "rewrite-analysis-run");
    click_at(cx, window, at, Default::default());
    wait_until(cx, "the analysis", |cx| {
        view(cx, &ws).read_with(cx, |v, _| v.size().result.is_some())
    });
    assert!(drawn(cx, window, "rewrite-detail-head"));
    let pane = bounds(cx, window, "rewrite-preview-body");
    let remove = bounds(cx, window, "rewrite-size-remove");
    assert!(
        pane.bottom() - remove.bottom() < gpui_kit::px(12.0),
        "the actions close the pane: {remove:?} in {pane:?}"
    );
}
