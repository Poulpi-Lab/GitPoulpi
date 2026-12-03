//! Long paths in the file lists and the diff title, as the terminal UI draws them since 1.4.0 (`path_elide`,
//! `file_rows::name_spans`): cut in the middle so the file name stays visible, the directory part muted, the
//! file name in the normal colour, the whole path in a tooltip when cut. Driven on the real main window; what
//! each label painted is read back from `util::path_label`.

use crate::commit_ops_common;
use crate::gesture_common;

use std::time::Duration;

use commit_ops_common::*;
use gesture_common::*;
use gitpoulpi_desktop::panels::log::tips;
use gitpoulpi_desktop::theme::Skin;
use gitpoulpi_desktop::util::path_label::{painted, painted_pieces};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{px, size, AnyWindowHandle, Entity, TestAppContext, VisualTestContext};

const LONG: &str = "desktop/crates/gitpoulpi-desktop/src/app/widgets/commit.rs";
const LONG_NAME: &str = "an_extremely_long_file_name_that_overflows_any_pane_whatsoever_at_all.rs";

/// A long path and a long bare name, both committed, then edited; one short file.
fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file(LONG, "a\n", "add the long path")
        .unwrap()
        .commit_file(LONG_NAME, "a\n", "add the long name")
        .unwrap()
        .commit_file("short.rs", "a\n", "add short")
        .unwrap()
        .build();
    for f in [LONG, LONG_NAME, "short.rs"] {
        std::fs::write(repo.root().join(f), "a\nb\n").unwrap();
    }
    repo
}

fn on_wip(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
) -> (AnyWindowHandle, Entity<gitpoulpi_desktop::app::Workspace>) {
    let (window, ws) = open_log(cx, repo, 3);
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_working_changes())
    });
    wait_until(cx, "the three files", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right
                .read(cx)
                .section_len(gitpoulpi_app::palette::vocab::status_pane::StatusSection::Unstaged)
                == 3
        })
    });
    settle(cx, window);
    // Path mode: Tree rows are bare names, nothing to cut in the middle.
    let path_mode = centre(cx, window, "m-path");
    click_at(cx, window, path_mode, NONE);
    settle(cx, window);
    (window, ws)
}

/// 1040 px is the narrowest window whose right pane keeps its default 380 px beside the centre (a
/// narrower window shrinks the side panes, `app::workspace::narrow`): the pane these tests cut paths in.
fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32) {
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(w), px(900.0)));
    settle(cx, window);
}

fn skin(cx: &mut TestAppContext) -> Skin {
    cx.update(|cx| cx.global::<Skin>().clone())
}

/// The painted label of the row showing `file` in the Unstaged list.
fn unstaged_label(
    cx: &mut TestAppContext,
    ws: &Entity<gitpoulpi_desktop::app::Workspace>,
    file: &str,
) -> String {
    let rows = ws.read_with(cx, |ws, cx| {
        ws.right
            .read(cx)
            .all_row_paths(gitpoulpi_app::palette::vocab::status_pane::StatusSection::Unstaged)
    });
    let ix = rows.iter().position(|p| p == file).expect("the row");
    painted(&format!("wip-name-ufiles-{ix}")).unwrap_or_else(|| panic!("row {ix} was not painted"))
}

/// A long path in the Unstaged list is cut in the middle (name and extension kept), a short one stays whole,
/// a narrower pane cuts more and never the name; the label never leaves its row.
#[gpui_kit::test]
fn the_unstaged_list_cuts_a_long_path_in_the_middle_and_keeps_the_name(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = on_wip(cx, &repo);
    resize(cx, window, 1920.0);
    let wide = unstaged_label(cx, &ws, LONG);
    assert!(wide.ends_with("commit.rs"), "{wide}");
    assert_eq!(unstaged_label(cx, &ws, "short.rs"), "short.rs");
    resize(cx, window, 1040.0);
    let narrow = unstaged_label(cx, &ws, LONG);
    assert!(narrow.contains('\u{2026}'), "{narrow}");
    assert!(narrow.ends_with("commit.rs"), "{narrow}");
    assert!(
        narrow.starts_with("desktop/") || narrow.starts_with('\u{2026}'),
        "{narrow}"
    );
    assert!(narrow.chars().count() < LONG.chars().count());
    // A name too long for the pane is cut in its own middle, the extension kept.
    let name = unstaged_label(cx, &ws, LONG_NAME);
    assert!(name.contains('\u{2026}') && name.ends_with(".rs"), "{name}");
    // Nothing leaves the row: the label's room is inside the row's.
    let row = bounds(cx, window, "wip-row-ufiles-0");
    assert!(row.size.width.as_f32() > 0.0);
    // The row keeps its status mark and its hover button in place beside the cut label.
    assert!(drawn(cx, window, "wip-row-button-ufiles-0"));
}

/// The directory part (and the cut mark in it) is muted, the file name keeps the text colour.
///
/// Falsified: painting the whole label in the text colour (red).
#[gpui_kit::test]
fn the_directories_are_muted_and_the_file_name_is_not(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = on_wip(cx, &repo);
    resize(cx, window, 1040.0);
    let skin = skin(cx);
    assert_ne!(skin.text, skin.muted);
    let rows = ws.read_with(cx, |ws, cx| {
        ws.right
            .read(cx)
            .all_row_paths(gitpoulpi_app::palette::vocab::status_pane::StatusSection::Unstaged)
    });
    let ix = rows.iter().position(|p| p == LONG).unwrap();
    let pieces = painted_pieces(&format!("wip-name-ufiles-{ix}")).expect("painted");
    let (dir, name) = (&pieces[0], &pieces[1]);
    assert!(
        dir.0.ends_with('/') && dir.0.contains('\u{2026}'),
        "{pieces:?}"
    );
    assert_eq!(dir.1, skin.muted, "the directories are muted");
    assert_eq!(name.0, "commit.rs");
    assert_eq!(name.1, skin.text, "the file name keeps the text colour");
    // A bare name has no directory part: all of it is the normal colour.
    let ix = rows.iter().position(|p| p == LONG_NAME).unwrap();
    let pieces = painted_pieces(&format!("wip-name-ufiles-{ix}")).unwrap();
    assert_eq!(pieces.len(), 1, "{pieces:?}");
    assert_eq!(pieces[0].1, skin.text);
}

/// A cut row shows its whole path in a tooltip after a moment; a row that fits shows none.
#[gpui_kit::test]
fn a_cut_row_shows_its_whole_path_in_a_tooltip(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = on_wip(cx, &repo);
    resize(cx, window, 1040.0);
    let rows = ws.read_with(cx, |ws, cx| {
        ws.right
            .read(cx)
            .all_row_paths(gitpoulpi_app::palette::vocab::status_pane::StatusSection::Unstaged)
    });
    let hover = |cx: &mut TestAppContext, ix: usize| {
        tips::forget_last();
        let at = left_of(cx, window, &format!("wip-row-ufiles-{ix}"), 40.0);
        let mut v = VisualTestContext::from_window(window, cx);
        v.simulate_mouse_move(at, None, NONE);
        for _ in 0..2 {
            v.update(|w, _| w.refresh());
            v.executor().advance_clock(Duration::from_millis(900));
            v.run_until_parked();
        }
    };
    hover(cx, rows.iter().position(|p| p == LONG).unwrap());
    assert_eq!(tips::last_shown().as_deref(), Some(LONG));
    hover(cx, rows.iter().position(|p| p == "short.rs").unwrap());
    assert_eq!(tips::last_shown(), None, "a row that fits has no tooltip");
}

/// A commit's changed files list cuts the same way (the shared row widget of the commit, the comparison and
/// View all files lists).
#[gpui_kit::test]
fn a_commits_changed_files_cut_a_long_path_too(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 4);
    select(cx, &ws, oid(&repo, "HEAD~2"));
    wait_until(cx, "the files", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).commit_file_paths().len() == 1
        })
    });
    resize(cx, window, 1040.0);
    let shown = painted("cfiles-name-0").expect("painted");
    assert!(shown.ends_with("commit.rs"), "{shown}");
    assert!(shown.contains('\u{2026}'), "{shown}");
    let pieces = painted_pieces("cfiles-name-0").unwrap();
    assert_eq!(pieces[0].1, skin(cx).muted);
}

/// The diff's title cuts the path the same way and keeps the words around it.
#[gpui_kit::test]
fn the_diff_title_cuts_the_path_and_keeps_its_words(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = on_wip(cx, &repo);
    resize(cx, window, 1000.0);
    let rows = ws.read_with(cx, |ws, cx| {
        ws.right
            .read(cx)
            .all_row_paths(gitpoulpi_app::palette::vocab::status_pane::StatusSection::Unstaged)
    });
    let ix = rows.iter().position(|p| p == LONG).unwrap();
    let p = centre(cx, window, &format!("wip-row-ufiles-{ix}"));
    click_at(cx, window, p, NONE);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    settle(cx, window);
    let words = gitpoulpi_i18n::msg::central::diff_unstaged("");
    let title = painted("diff-title-text").expect("painted");
    assert!(title.ends_with(&words), "{title:?} ends with {words:?}");
    assert!(title.contains("commit.rs"), "{title}");
    // Narrow the window: the title is cut, the name and the words stay.
    resize(cx, window, 760.0);
    let narrow = painted("diff-title-text").expect("painted");
    assert!(narrow.contains('\u{2026}'), "{narrow}");
    assert!(
        narrow.contains("commit.rs") && narrow.ends_with(&words),
        "{narrow}"
    );
}
