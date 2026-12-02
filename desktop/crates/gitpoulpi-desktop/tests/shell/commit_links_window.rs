//! The commit details' two ids as the terminal UI has them since 1.4.0: `parent: <id>` selects the parent in
//! the Log (tooltip "Jump to commit in graph"), `commit: <id>` copies (tooltip "Copy"), both light under the
//! pointer; the palette's `Commit: Go to Parent` does the first by keyboard, grayed without a selected
//! commit, with a status line for a root commit.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gesture_common::*;
use gitpoulpi_app::palette::{PaletteCommand, PaletteContext};
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::commands::{self, Command};
use gitpoulpi_desktop::panels::log::tips;
use gitpoulpi_i18n::msg::{commit_detail as cd, tooltip};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

fn repo() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .commit_file("c.txt", "c\n", "add c")
        .unwrap()
        .build()
}

fn on(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    rev: &str,
) -> (AnyWindowHandle, Entity<Workspace>) {
    let (window, ws) = open_log(cx, repo, 4);
    select(cx, &ws, oid(repo, rev));
    wait_until(cx, "the details", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).shows_commit() && !ws.right.read(cx).commit_file_paths().is_empty()
        })
    });
    settle(cx, window);
    (window, ws)
}

/// Rests the pointer on `at` long enough for a tooltip.
fn rest_on(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    at: gpui_kit::Point<gpui_kit::Pixels>,
) {
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, NONE);
    for _ in 0..2 {
        v.update(|w, _| w.refresh());
        v.executor()
            .advance_clock(std::time::Duration::from_millis(900));
        v.run_until_parked();
    }
}

fn go_to_parent(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.update_window(window, |_, w, cx| {
        commands::run(Command::Palette(PaletteCommand::GoToParentCommit), w, cx)
    })
    .unwrap();
    cx.run_until_parked();
}

/// `parent: <id>` says "Jump to commit in graph", `commit: <id>` says "Copy".
///
/// Falsified: dropping the parent link's tooltip (red).
#[gpui_kit::test]
fn the_parent_and_the_commit_id_have_their_tooltips(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = on(cx, &repo, "HEAD~1");
    tips::forget_last();
    let at = centre(cx, window, "detail-parent");
    rest_on(cx, window, at);
    assert_eq!(
        tips::last_shown().as_deref(),
        Some(tooltip::JUMP_TO_COMMIT_IN_GRAPH.get())
    );
    tips::forget_last();
    let at = centre(cx, window, "detail-commit");
    rest_on(cx, window, at);
    assert_eq!(tips::last_shown().as_deref(), Some(tooltip::COPY.get()));
}

/// A click on the parent id selects the parent in the Log, and so does the palette's `Commit: Go to Parent`.
#[gpui_kit::test]
fn the_parent_link_and_the_palette_select_the_parent_in_the_log(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = on(cx, &repo, "HEAD");
    let selected =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit());
    assert_eq!(selected(cx), Some(oid(&repo, "HEAD")));
    let p = centre(cx, window, "detail-parent");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the parent", |cx| {
        selected(cx) == Some(oid(&repo, "HEAD~1"))
    });
    go_to_parent(cx, window);
    wait_until(cx, "the grandparent", |cx| {
        selected(cx) == Some(oid(&repo, "HEAD~2"))
    });
}

/// On a root commit there is no parent: the status line says so and the selection stays.
#[gpui_kit::test]
fn go_to_parent_on_a_root_commit_says_so_in_the_status_line(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = on(cx, &repo, "HEAD");
    let root = repo.git(&["rev-list", "--max-parents=0", "HEAD"]);
    let root = gitpoulpi_core::domain::Oid::from_hex(root.trim()).unwrap();
    select(cx, &ws, root);
    settle(cx, window);
    go_to_parent(cx, window);
    let said = cx.update(|cx| commands::status::current(cx));
    assert_eq!(said.as_deref(), Some(cd::NO_PARENT.get()));
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit()),
        Some(root)
    );
}

/// The palette row exists, and is grayed with the shared reason while no commit is selected.
#[gpui_kit::test]
fn the_palette_row_go_to_parent_is_grayed_without_a_selected_commit(_cx: &mut TestAppContext) {
    let find = |ctx: PaletteContext| {
        commands::palette::rows("Commit: Go to Parent", ctx)
            .into_iter()
            .find(|r| r.label.as_ref() == "Commit: Go to Parent")
            .expect("the row is listed")
    };
    let off = find(PaletteContext::default());
    assert!(
        off.dim && off.reason.is_some(),
        "grayed without a selected commit"
    );
    let on = find(PaletteContext {
        selected_commit: true,
        ..PaletteContext::default()
    });
    assert!(!on.dim && on.reason.is_none());
}
