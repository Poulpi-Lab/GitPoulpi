//! `Ctrl+N` flags the right pane's parts like the terminal UI: on the working changes each list and the
//! commit form's Summary, on a commit's details the files list and its controls; a typed flag does what a
//! click on the part does. The `Ctrl+N` hint takes at most four rows and closes with `?=all keys`.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gesture_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::commands::nav_badges::{char_for, NavTarget};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Focusable as _, TestAppContext};

type Opened = (AnyWindowHandle, Entity<Workspace>);

fn dirty() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "a changed\n").unwrap();
    std::fs::write(repo.root().join("n.txt"), "new\n").unwrap();
    repo.git(&["add", "a.txt"]);
    repo
}

fn open_wip(cx: &mut TestAppContext, repo: &FixtureRepo) -> Opened {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let opened = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    let ws = opened.1.clone();
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            let r = ws.right.read(cx);
            r.shows_working_changes()
                && r.section_len(StatusSection::Unstaged) == 1
                && r.section_len(StatusSection::Staged) == 1
        })
    });
    opened
}

fn badge(cx: &mut TestAppContext, t: NavTarget) -> char {
    cx.update(|cx| char_for(t, cx))
        .unwrap_or_else(|| panic!("{t:?} has a flag"))
}

fn press_badge(cx: &mut TestAppContext, window: AnyWindowHandle, c: char) {
    let key: &'static str = Box::leak(c.to_string().into_boxed_str());
    press(cx, window, key);
}

fn drawn_flag(cx: &mut TestAppContext, window: AnyWindowHandle, c: char) -> bool {
    drawn(cx, window, &format!("nav-badge-{c}"))
}

#[gpui_kit::test]
fn ctrl_n_flags_each_status_list_and_the_summary_and_a_badge_acts_like_a_click(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, ws) = open_wip(cx, &repo);
    settle(cx, window);
    press(cx, window, "ctrl-n");
    settle(cx, window);
    let un = badge(cx, NavTarget::StatusSection(StatusSection::Unstaged));
    let st = badge(cx, NavTarget::StatusSection(StatusSection::Staged));
    let sum = badge(cx, NavTarget::ComposerSummary);
    let log = badge(cx, NavTarget::Log);
    assert!(
        un != st && st != sum && sum != log,
        "{un}{st}{sum}{log} are distinct"
    );
    // Each is on screen, on its own part, the Unstaged box's above the Staged box's above the Summary's.
    for c in [un, st, sum] {
        assert!(drawn_flag(cx, window, c), "flag {c} is drawn");
    }
    let (fu, fs, fm) = (
        bounds(cx, window, &format!("nav-badge-{un}")),
        bounds(cx, window, &format!("nav-badge-{st}")),
        bounds(cx, window, &format!("nav-badge-{sum}")),
    );
    assert!(fu.origin.y < fs.origin.y && fs.origin.y < fm.origin.y);
    let (bu, bs) = (
        bounds(cx, window, "wip-box-unstaged"),
        bounds(cx, window, "wip-box-staged"),
    );
    assert!(bu.contains(&fu.origin) && bs.contains(&fs.origin));
    assert!(bounds(cx, window, "composer-summary").contains(&fm.origin));

    // The Staged badge puts the cursor in the Staged list; no field has the keyboard.
    press_badge(cx, window, st);
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.right.read(cx).cursor_section()),
        Some(StatusSection::Staged),
        "the Staged badge lands in the Staged list"
    );
    settle(cx, window);
    assert!(!drawn_flag(cx, window, un), "the flags go with the key");

    // The Summary badge gives the keyboard to the Summary field, as a click on it does.
    press(cx, window, "ctrl-n");
    settle(cx, window);
    let sum = badge(cx, NavTarget::ComposerSummary);
    assert!(!cx
        .update_window(window, |_, w, cx| ws
            .read(cx)
            .right
            .read(cx)
            .composer_focused(w, cx))
        .unwrap());
    press_badge(cx, window, sum);
    assert!(
        cx.update_window(window, |_, w, cx| ws
            .read(cx)
            .right
            .read(cx)
            .composer_focused(w, cx))
            .unwrap(),
        "the Summary badge focuses the Summary"
    );
}

#[gpui_kit::test]
fn ctrl_n_flags_the_commit_details_controls_and_each_badge_does_its_click(cx: &mut TestAppContext) {
    let repo = dirty();
    repo.git(&["reset", "-q"]);
    let (window, ws) = open_log(cx, &repo, 3);
    // Selecting a commit shows its details.
    select(cx, &ws, oid_of_head(&repo));
    wait_until(cx, "the details", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_commit())
    });
    settle(cx, window);
    press(cx, window, "ctrl-n");
    settle(cx, window);
    let files = badge(cx, NavTarget::CommitFiles);
    let tree = badge(cx, NavTarget::CommitPathTree);
    let sort = badge(cx, NavTarget::CommitSort);
    let all = badge(cx, NavTarget::CommitViewAll);
    let filter = badge(cx, NavTarget::CommitFilter);
    let mut chars = vec![files, tree, sort, all, filter];
    chars.sort();
    chars.dedup();
    assert_eq!(chars.len(), 5, "five distinct flags");
    for c in &chars {
        assert!(drawn_flag(cx, window, *c), "flag {c} is drawn");
    }
    // The action badges flip their control.
    let was = ws.read_with(cx, |ws, cx| ws.right.read(cx).is_tree());
    press_badge(cx, window, tree);
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.right.read(cx).is_tree()),
        !was,
        "the Path/Tree badge flips the mode"
    );
    press(cx, window, "ctrl-n");
    settle(cx, window);
    let all = badge(cx, NavTarget::CommitViewAll);
    let before = ws.read_with(cx, |ws, cx| ws.right.read(cx).view_all_on());
    press_badge(cx, window, all);
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.right.read(cx).view_all_on()),
        !before,
        "the View all files badge flips the checkbox"
    );
    // The filter badge gives the keyboard to the filter field.
    press(cx, window, "ctrl-n");
    settle(cx, window);
    let filter = badge(cx, NavTarget::CommitFilter);
    press_badge(cx, window, filter);
    assert!(
        cx.update_window(window, |_, w, cx| ws
            .read(cx)
            .right
            .read(cx)
            .field_focused(w, cx))
            .unwrap(),
        "the filter takes the keyboard"
    );
}

#[gpui_kit::test]
fn the_ctrl_n_hint_is_the_terminal_uis_four_rows_closing_with_all_keys(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, _ws) = open_wip(cx, &repo);
    settle(cx, window);
    press(cx, window, "ctrl-n");
    settle(cx, window);
    let rows = cx
        .update(|cx| gitpoulpi_desktop::commands::keys::pending_hint_rows(70, cx))
        .expect("Ctrl+N waits");
    assert!(rows.len() <= 4, "{rows:?}");
    let last = rows.last().unwrap();
    assert!(
        rows.iter().any(|r| r.contains("=all keys")),
        "{rows:?} names the help key"
    );
    assert!(last.contains("Esc"), "{last:?}");
    // On screen: at most four lines under the panes.
    let drawn_rows = bounds(cx, window, "prefix-hint").size.height;
    let one_row = gitpoulpi_desktop::zoom::scale(12.0);
    assert!(
        f32::from(drawn_rows) < one_row * 5.0 * 1.6 + 16.0,
        "{drawn_rows:?}"
    );
    press(cx, window, "escape");
}

#[gpui_kit::test]
fn ctrl_n_flags_the_commit_column_beside_a_diff_and_its_key_focuses_it(cx: &mut TestAppContext) {
    use gitpoulpi_app::palette::vocab::commit_column::ColumnState;
    let repo = dirty();
    repo.git(&["reset", "-q"]);
    let (window, ws) = open_log(cx, &repo, 3);
    remember_all(cx, &ws);
    select(cx, &ws, oid_of_head(&repo));
    wait_until(cx, "the details", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).shows_commit() && !ws.right.read(cx).commit_file_paths().is_empty()
        })
    });
    settle(cx, window);
    // A commit's diff opens beside the column listing the commits (the `All` choice).
    let row = centre(cx, window, "cfiles-row-0");
    click_at(cx, window, row, NONE);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    run(cx, window, "palette.commit_column_set_graph");
    settle(cx, window);
    let state = cx
        .update_window(window, |_, w, cx| ws.read(cx).column_state(w, cx))
        .unwrap();
    assert_eq!(
        state,
        ColumnState::Graph,
        "the column is shown beside the diff"
    );

    press(cx, window, "ctrl-n");
    settle(cx, window);
    let column = badge(cx, NavTarget::CommitColumn);
    let log = badge(cx, NavTarget::Log);
    assert_ne!(column, log, "each pane has its own flag");
    assert!(drawn_flag(cx, window, column), "the column's flag is drawn");
    assert!(drawn_flag(cx, window, log), "the diff's flag is drawn");
    // The column is the left of the two, so its flag is too.
    let (x_column, x_log) = (
        centre(cx, window, &format!("nav-badge-{column}")).x,
        centre(cx, window, &format!("nav-badge-{log}")).x,
    );
    assert!(x_column < x_log, "{x_column:?} is left of {x_log:?}");
    // Its key gives the keyboard to the column.
    let focused = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, w, cx| {
            ws.read(cx)
                .column
                .read(cx)
                .focus_handle(cx)
                .contains_focused(w, cx)
        })
        .unwrap()
    };
    assert!(!focused(cx), "not focused before the key");
    press_badge(cx, window, column);
    assert!(focused(cx), "the column's key focuses it");
}
