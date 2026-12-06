//! The views opened from a file laid out and driven as the terminal UI's, with real gestures: the File
//! History's Blame half has its title, All keeps the Blame beside the commits, `d` from a Blame keeps the
//! commits column, the File / All control is one joined control, Tab leaves the keys with a Blame, and
//! filtering a commit's files keeps the cursor's row (not its file).

use crate::commit_ops_common;
use crate::gesture_common;
use crate::history_window::{history_repo, open_history};

use commit_ops_common::*;
use gesture_common::{bounds, centre, click_at, drawn, settle};
use gitpoulpi_app::palette::vocab::commit_column::ColumnState;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::file_views::insight::InsightPanel;
use gitpoulpi_desktop::ref_target::FileSide;
use gitpoulpi_link::history_model::ViewMode;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

fn column(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) -> ColumnState {
    cx.update_window(window, |_, w, cx| ws.read(cx).column_state(w, cx))
        .unwrap()
}

fn blame_ready(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    ws.read_with(cx, |ws, cx| {
        ws.insight_view()
            .is_some_and(|i| i.read(cx).blame_state().is_some())
    })
}

/// The stand-alone Blame of `b.txt` at HEAD.
fn open_blame(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
) -> (AnyWindowHandle, Entity<Workspace>, Entity<InsightPanel>) {
    let (window, ws) = open_log(cx, repo, 5);
    remember_all(cx, &ws);
    select(cx, &ws, oid_of_head(repo));
    ws.update(cx, |ws, cx| {
        ws.right
            .update(cx, |r, cx| r.select_file("b.txt", FileSide::Commit, cx))
    });
    run(cx, window, "palette.blame");
    wait_until(cx, "the blame", |cx| blame_ready(cx, &ws));
    settle(cx, window);
    let panel = ws
        .read_with(cx, |ws, _| ws.insight_view().cloned())
        .unwrap();
    (window, ws, panel)
}

#[gpui_kit::test]
fn the_history_blame_has_its_title_and_all_keeps_the_blame_beside_the_commits(
    cx: &mut TestAppContext,
) {
    let repo = history_repo();
    let (window, ws, panel) = open_history(cx, &repo);
    press(cx, window, "b");
    assert_eq!(panel.read_with(cx, |p, _| p.mode()), ViewMode::Blame);
    wait_until(cx, "the blame half", |cx| {
        panel.read_with(cx, |p, cx| {
            p.insight()
                .is_some_and(|i| i.read(cx).blame_state().is_some())
        })
    });
    settle(cx, window);
    // "Blame - b.txt @ sha" over the half, as the terminal UI's History Blame.
    assert!(
        drawn(cx, window, "insight-title"),
        "the Blame half has its title"
    );
    let p = centre(cx, window, "column-all");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the History left for the Log column", |cx| {
        ws.read_with(cx, |ws, _| ws.history_view().is_none())
    });
    settle(cx, window);
    assert!(blame_ready(cx, &ws), "the Blame stays beside the commits");
    assert_eq!(column(cx, window, &ws), ColumnState::Graph);
}

#[gpui_kit::test]
fn d_from_a_blame_keeps_the_commits_column_beside_the_diff(cx: &mut TestAppContext) {
    let repo = history_repo();
    let (window, ws, _panel) = open_blame(cx, &repo);
    run(cx, window, "palette.commit_column_set_graph");
    settle(cx, window);
    assert_eq!(column(cx, window, &ws), ColumnState::Graph);
    press(cx, window, "d");
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    settle(cx, window);
    assert_eq!(
        column(cx, window, &ws),
        ColumnState::Graph,
        "the commits column stays beside the diff"
    );
}

#[gpui_kit::test]
fn the_file_and_all_segments_are_one_joined_control(cx: &mut TestAppContext) {
    let repo = history_repo();
    let (window, _ws, _panel) = open_blame(cx, &repo);
    let file = bounds(cx, window, "column-file");
    let all = bounds(cx, window, "column-all");
    let gap = (all.left() - file.right()).as_f32();
    // A one-pixel rule between them, no gap (the terminal UI's ` File │ All `).
    assert!((0.0..=1.5).contains(&gap), "File and All touch: gap {gap}");
}

#[gpui_kit::test]
fn tab_leaves_the_keys_with_the_blame(cx: &mut TestAppContext) {
    let repo = history_repo();
    let (window, _ws, panel) = open_blame(cx, &repo);
    let at = panel.read_with(cx, |p, _| p.cursor());
    press(cx, window, "j");
    assert_eq!(
        panel.read_with(cx, |p, _| p.cursor()),
        at + 1,
        "j moves the Blame's cursor"
    );
    press(cx, window, "tab");
    press(cx, window, "j");
    assert_eq!(
        panel.read_with(cx, |p, _| p.cursor()),
        at + 2,
        "j still moves the Blame's cursor after Tab"
    );
}

/// A commit changing five files, two of them Markdown.
fn five_files() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    for f in ["a.md", "b.rs", "c.md", "d.rs", "e.rs"] {
        std::fs::write(repo.root().join(f), format!("{f}\n")).unwrap();
    }
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "five files"]);
    repo
}

#[gpui_kit::test]
fn filtering_the_files_keeps_the_cursor_row_not_its_file(cx: &mut TestAppContext) {
    let repo = five_files();
    let (window, ws) = open_log(cx, &repo, 2);
    select(cx, &ws, oid_of_head(&repo));
    let rows =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_row_paths());
    wait_until(cx, "the files", |cx| rows(cx).len() == 5);
    let before = rows(cx);
    let kept: Vec<String> = before
        .iter()
        .filter(|p| p.contains("rs"))
        .cloned()
        .collect();
    // A row whose index lands on another file once the filter is typed (whatever the sort order).
    let row = (0..before.len())
        .find(|&i| kept[i.min(kept.len() - 1)] != before[i])
        .expect("a row that moves");
    let picked = before[row].clone();
    ws.update(cx, |ws, cx| {
        ws.right
            .update(cx, |r, cx| r.select_file(&picked, FileSide::Commit, cx))
    });
    settle(cx, window);
    let p = centre(cx, window, "detail-filter");
    click_at(cx, window, p, NONE);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_input("rs");
    settle(cx, window);
    let after = rows(cx);
    assert_eq!(after.len(), 3, "the .rs files: {after:?}");
    assert_eq!(after, kept);
    let want = after[row.min(after.len() - 1)].clone();
    assert_ne!(want, picked, "the fixture tells the row from the file");
    let cursor = ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_cursor_path());
    assert_eq!(cursor, Some(want), "the cursor keeps its row");
}
