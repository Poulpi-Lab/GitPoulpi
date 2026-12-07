//! Headless tests of what the Radar carries to a repository's tab (check out a request, reveal it in the
//! sidebar, create its worktree, start work on an issue): the action waits in the sections until the refs
//! or the host's lists are in, then runs once. The window is the hosting tests' (fake host, fixture
//! repository with a local bare remote, no socket).

use crate::hosting_common;

use gitpoulpi_link::hosting_rows::{HostingList, HostingRow};
use gitpoulpi_link::radar::pending::Pending;
use gpui_kit::TestAppContext;
use hosting_common::*;

fn carry(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    p: Pending,
) {
    ws.update(cx, |ws, cx| ws.carry_radar(p, cx));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_carried_checkout_checks_the_requests_branch_out_once_and_undoes_as_one_entry(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    repo.git(&["checkout", "main"]);
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    carry(cx, &ws, Pending::CheckoutPr { number: 1 });
    wait_until(cx, "the branch checked out", |_| head(&repo) == "topic");
    wait_until(cx, "an entry to undo", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.backend()
                .can_undo_redo(gitpoulpi_core::domain::Direction::Undo)
        })
    });
    run(cx, window, "global.undo");
    wait_until(cx, "the checkout undone", |_| head(&repo) == "main");
    // Taken once: nothing waits any more.
    assert!(!hosting(cx, &ws).read_with(cx, |h, _| h.carrying()));
}

#[gpui_kit::test]
fn a_carried_show_selects_the_row_and_says_when_the_item_is_not_listed(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (_window, ws) = open(cx, &repo, &host, true);
    carry(
        cx,
        &ws,
        Pending::Show {
            pr: true,
            number: 2,
        },
    );
    let cursor = hosting(cx, &ws)
        .read_with(cx, |h, _| h.cursor().cloned())
        .expect("a row is selected");
    assert_eq!(cursor.list, HostingList::Pulls);
    assert!(matches!(cursor.row, HostingRow::Pull(_, _)), "{cursor:?}");
    // An item the list does not know says so.
    carry(
        cx,
        &ws,
        Pending::Show {
            pr: false,
            number: 999,
        },
    );
    let said = notice(cx, &ws);
    assert!(said.contains("#999"), "{said}");
}

#[gpui_kit::test]
fn carried_start_work_and_worktree_open_their_forms(cx: &mut TestAppContext) {
    let repo = repo();
    repo.git(&["checkout", "main"]);
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    carry(
        cx,
        &ws,
        Pending::StartWork {
            branch: "10-fix-it".into(),
        },
    );
    // The terminal UI's `HostingEffect::NewBranch`: the inline box on HEAD's row, the name typed.
    wait_until(cx, "the new-branch box", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).inline_name_open())
    });
    assert!(!dialog_open(cx, window));
    let name = ws.read_with(cx, |ws, cx| ws.log.read(cx).inline_name_text(cx));
    assert_eq!(name.as_deref(), Some("10-fix-it"));
    key(cx, window, "escape");
    carry(
        cx,
        &ws,
        Pending::Worktree {
            branch: "topic".into(),
        },
    );
    wait_until(cx, "the worktree form", |cx| dialog_open(cx, window));
    let branch = form(cx).read_with(cx, |f, cx| f.values(cx).text(3).to_string());
    assert_eq!(branch, "topic");
}
