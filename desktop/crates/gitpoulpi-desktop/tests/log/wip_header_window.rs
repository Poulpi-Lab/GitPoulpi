//! The working-changes header on a detached HEAD (a rebase stopped on a conflict, a checked-out commit)
//! says "on (detached)" as the terminal UI's does, never "on " with nothing after it.

use crate::log_audit_common;

use gpui_kit::TestAppContext;
use log_audit_common::*;

#[gpui_kit::test]
fn a_detached_head_reads_on_detached_in_the_wip_header(cx: &mut TestAppContext) {
    let repo = small_repo();
    repo.git(&["checkout", "--detach"]);
    std::fs::write(repo.root().join("a.txt"), "changed\n").unwrap();
    let mut win = open_drawn(cx, repo, 3);
    let wip = row_center(&mut win, 0);
    click_at(cx, &mut win, wip, NO_MODS);
    let title = win
        .ws
        .read_with(&mut win.v, |ws, cx| ws.right.read(cx).wip_title());
    assert_eq!(title, "1 file change on (detached)");
}
