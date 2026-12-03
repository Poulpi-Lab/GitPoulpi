//! Edit in Working Directory from the diff, driven as a person drives it: a real click opens the file's
//! diff, the terminal UI's key (`e`, the registry's `diff.edit`) or the bar's Edit opens the built-in editor
//! on the working-tree copy, typing goes through the platform's input handler, `Ctrl+S` saves to disk, `Esc`
//! goes back to the diff, which shows what was saved. With unsaved work `Esc` asks first; a file that is
//! not on disk any more is refused.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::{dialog_open, open, press, wait_until, NONE};
use gesture_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::editor::EditorPanel;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, EntityInputHandler as _, TestAppContext};

type Opened = (AnyWindowHandle, Entity<Workspace>);

const SOURCE: &str = "alpha\nbeta\ngamma\n";

/// notes.txt committed, then edited in the working tree.
fn dirty() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("notes.txt", SOURCE, "add notes")
        .unwrap()
        .build();
    std::fs::write(
        repo.root().join("notes.txt"),
        "alpha\nbeta changed\ngamma\n",
    )
    .unwrap();
    repo
}

/// The window on `repo`, then a real click on the changed file's row: its diff opens.
fn open_diff_by_click(cx: &mut TestAppContext, repo: &FixtureRepo) -> Opened {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).section_len(StatusSection::Unstaged) == 1
                && ws.right.read(cx).shows_working_changes()
        })
    });
    let p = centre(cx, window, "wip-row-ufiles-0");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.diff_is_open() && !ws.diff.read(cx).hunk_rows().is_empty()
        })
    });
    settle(cx, window);
    (window, ws)
}

fn editor(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<Entity<EditorPanel>> {
    ws.read_with(cx, |ws, _| ws.editor_view().cloned())
}

fn wait_editor(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Entity<EditorPanel> {
    wait_until(cx, "the editor", |cx| editor(cx, ws).is_some());
    editor(cx, ws).unwrap()
}

/// Types `text` the way the platform delivers it: through the focused input handler.
fn type_text(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ed: &Entity<EditorPanel>,
    text: &str,
) {
    cx.update_window(window, |_, w, cx| {
        ed.update(cx, |e, cx| e.replace_text_in_range(None, text, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
}

/// Every text the diff shows, both halves, row by row.
fn diff_text(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> String {
    ws.read_with(cx, |ws, cx| {
        let d = ws.diff.read(cx);
        (0..d.row_count())
            .flat_map(|ix| [d.row_pieces(ix, 0, cx), d.row_pieces(ix, 1, cx)])
            .map(|pieces| pieces.into_iter().map(|p| p.0).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    })
}

fn disk(repo: &FixtureRepo) -> String {
    std::fs::read_to_string(repo.root().join("notes.txt")).unwrap()
}

#[gpui_kit::test]
fn e_in_the_diff_edits_the_working_file_saves_it_and_the_diff_follows(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws) = open_diff_by_click(cx, &repo);
    assert!(diff_text(cx, &ws).contains("beta changed"));
    assert!(!diff_text(cx, &ws).contains("edited here"));
    // The key goes where a person's would: to whatever has the keyboard after the click on the file.
    press(cx, window, "e");
    let ed = wait_editor(cx, &ws);
    assert_eq!(ed.read_with(cx, |e, _| e.text().to_string()), disk(&repo));
    type_text(cx, window, &ed, "edited here\n");
    press(cx, window, "ctrl-s");
    assert_eq!(disk(&repo), "edited here\nalpha\nbeta changed\ngamma\n");
    // Esc leaves the (saved) editor: the diff under it is back and shows the saved text.
    press(cx, window, "escape");
    assert!(editor(cx, &ws).is_none());
    assert!(ws.read_with(cx, |ws, _| ws.diff_is_open()));
    wait_until(cx, "the diff follows the save", |cx| {
        diff_text(cx, &ws).contains("edited here")
    });
}

#[gpui_kit::test]
fn esc_with_unsaved_work_asks_and_discard_leaves_the_file_and_the_diff_as_they_were(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, ws) = open_diff_by_click(cx, &repo);
    let before = (disk(&repo), diff_text(cx, &ws));
    press(cx, window, "e");
    let ed = wait_editor(cx, &ws);
    type_text(cx, window, &ed, "never saved\n");
    // Esc with unsaved work asks (the editor stays); `c` keeps editing.
    press(cx, window, "escape");
    assert!(dialog_open(cx, window), "the unsaved-changes question");
    press(cx, window, "c");
    assert!(editor(cx, &ws).is_some(), "kept editing");
    // Esc again, `d`: discarded, back on the diff, nothing written.
    press(cx, window, "escape");
    press(cx, window, "d");
    assert!(editor(cx, &ws).is_none());
    assert!(ws.read_with(cx, |ws, _| ws.diff_is_open()));
    assert_eq!((disk(&repo), diff_text(cx, &ws)), before);
}

#[gpui_kit::test]
fn the_bars_edit_button_opens_the_editor_on_the_diffs_file(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws) = open_diff_by_click(cx, &repo);
    let p = centre(cx, window, "view-bar-edit");
    click_at(cx, window, p, NONE);
    let ed = wait_editor(cx, &ws);
    assert_eq!(
        ed.read_with(cx, |e, _| e.path.clone()),
        std::path::PathBuf::from("notes.txt")
    );
}

/// A commit's diff edits the working-tree copy of the same path, as the terminal UI's does.
#[gpui_kit::test]
fn e_in_a_commits_diff_edits_the_working_tree_copy(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws) = commit_ops_common::open_log(cx, &repo, 2);
    commit_ops_common::remember_all(cx, &ws);
    commit_ops_common::select(cx, &ws, commit_ops_common::oid(&repo, "HEAD"));
    wait_until(cx, "the commit's files", |cx| {
        ws.read_with(cx, |ws, cx| {
            !ws.right.read(cx).commit_file_paths().is_empty()
        })
    });
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.select_file(
                "notes.txt",
                gitpoulpi_desktop::ref_target::FileSide::Commit,
                cx,
            )
        })
    });
    commit_ops_common::run(cx, window, "palette.open_diff");
    wait_until(cx, "the commit file's diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    press(cx, window, "e");
    let ed = wait_editor(cx, &ws);
    assert_eq!(ed.read_with(cx, |e, _| e.text().to_string()), disk(&repo));
}

#[gpui_kit::test]
fn a_file_deleted_from_the_working_tree_is_refused(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("notes.txt", SOURCE, "add notes")
        .unwrap()
        .build();
    std::fs::remove_file(repo.root().join("notes.txt")).unwrap();
    let (window, ws) = open_diff_by_click(cx, &repo);
    press(cx, window, "e");
    assert!(editor(cx, &ws).is_none(), "nothing to edit");
    let said =
        cx.update(|cx| gitpoulpi_desktop::commands::status::current(cx).map(|s| s.to_string()));
    assert_eq!(
        said.as_deref(),
        Some(gitpoulpi_i18n::msg::editor::not_in_tree("notes.txt").as_str())
    );
    assert!(
        ws.read_with(cx, |ws, _| ws.diff_is_open()),
        "the diff stays"
    );
}

/// The palette's Edit in Working Directory, typed and run with Enter as a person would.
fn palette_edit(cx: &mut TestAppContext, window: AnyWindowHandle) {
    use gitpoulpi_desktop::commands::{context, palette};
    // The window's own state, as Ctrl+P reads it.
    let picker = cx
        .update_window(window, |_, w, cx| {
            let state = context::window_state(w, cx);
            palette::open_with_state(state, w, cx)
        })
        .unwrap();
    cx.run_until_parked();
    let label = gitpoulpi_i18n::msg::palette::FILE_EDIT_IN_WORKING_DIRECTORY.get();
    cx.update_window(window, |_, w, cx| {
        picker.update(cx, |p, cx| p.set_query(label, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
    let dim = picker.read_with(cx, |p, _| p.rows().first().map(|r| r.dim));
    assert_eq!(dim, Some(false), "the row is offered");
    press(cx, window, "enter");
}

/// a.txt and b.txt committed together (HEAD, with the fixture's message file), both edited in the working tree.
fn two_files() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .write_worktree("a.txt", b"a\n")
        .unwrap()
        .stage("a.txt")
        .unwrap()
        .write_worktree("b.txt", b"b\n")
        .unwrap()
        .stage("b.txt")
        .unwrap()
        .commit("add a and b")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "a on disk\n").unwrap();
    std::fs::write(repo.root().join("b.txt"), "b on disk\n").unwrap();
    repo
}

fn select_commit_file(cx: &mut TestAppContext, ws: &Entity<Workspace>, path: &'static str) {
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.select_file(path, gitpoulpi_desktop::ref_target::FileSide::Commit, cx)
        })
    });
    cx.run_until_parked();
}

/// From the Log, with a commit's file selected and no view open, the palette edits that file's working-tree
/// copy (the terminal UI's `insight_target_path` includes the commit's file).
#[gpui_kit::test]
fn the_palette_edits_the_working_copy_of_the_commit_file_selected(cx: &mut TestAppContext) {
    let repo = two_files();
    let (window, ws) = commit_ops_common::open_log(cx, &repo, 2);
    commit_ops_common::remember_all(cx, &ws);
    commit_ops_common::select(cx, &ws, commit_ops_common::oid(&repo, "HEAD"));
    wait_until(cx, "the commit's files", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).commit_file_paths().len() >= 2
        })
    });
    select_commit_file(cx, &ws, "b.txt");
    assert!(!ws.read_with(cx, |ws, _| ws.diff_is_open()));
    palette_edit(cx, window);
    let ed = wait_editor(cx, &ws);
    assert_eq!(
        ed.read_with(cx, |e, _| e.path.clone()),
        std::path::PathBuf::from("b.txt")
    );
    assert_eq!(ed.read_with(cx, |e, _| e.text().to_string()), "b on disk\n");
}

/// The File View's file wins over the file the pane has selected, as in the terminal UI.
#[gpui_kit::test]
fn the_palette_edits_the_file_views_file_first(cx: &mut TestAppContext) {
    let repo = two_files();
    let (window, ws) = commit_ops_common::open_log(cx, &repo, 2);
    commit_ops_common::remember_all(cx, &ws);
    commit_ops_common::select(cx, &ws, commit_ops_common::oid(&repo, "HEAD"));
    wait_until(cx, "the commit's files", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).commit_file_paths().len() >= 2
        })
    });
    select_commit_file(cx, &ws, "a.txt");
    commit_ops_common::run(cx, window, "palette.file_view");
    wait_until(cx, "the File View", |cx| {
        ws.read_with(cx, |ws, _| ws.insight_view().is_some())
    });
    // The pane's selection moves on; the File View still shows a.txt.
    select_commit_file(cx, &ws, "b.txt");
    assert!(ws.read_with(cx, |ws, _| ws.insight_view().is_some()));
    palette_edit(cx, window);
    let ed = wait_editor(cx, &ws);
    assert_eq!(
        ed.read_with(cx, |e, _| e.path.clone()),
        std::path::PathBuf::from("a.txt")
    );
}
