//! A failed operation in the status line, as the terminal UI's footer shows it: one line in the error
//! style, "error: <operation> failed: <reason>", in place of the key hints; never git's own lines drawn
//! over the toolbar. Driven by the real gestures: a right click on a commit, a click on "Revert commit...",
//! Enter on the confirmation.

use crate::log_audit_common::*;

use gitpoulpi_i18n::msg;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_failed_revert_says_why_on_one_line_of_the_status_line(cx: &mut TestAppContext) {
    let repo = small_repo();
    // Local changes to the files of the commits block the revert.
    std::fs::write(repo.root().join("a.txt"), "local\n").unwrap();
    std::fs::write(repo.root().join("b.txt"), "local\n").unwrap();
    let mut win = open_drawn(cx, repo, 3);
    let ix = 2; // a commit under the WIP row
    let at = message_point(&mut win, ix);
    right_click_at(cx, &mut win, at);
    let rows = menu_rows(cx, &win).expect("the commit menu is open");
    let revert = menu_ix(&rows, msg::menu_log::REVERT.get());
    click_menu_row(cx, &mut win, revert);
    press_key(cx, &mut win, "enter");
    let want = "error: Revert failed: Local changes would be overwritten.";
    let ws = win.ws.clone();
    crate::commit_ops_common::wait_until(cx, "the failure", |cx| {
        ws.read_with(cx, |ws, cx| ws.notice(cx).is_some_and(|n| n.error))
    });
    redraw(cx, &mut win);
    let text = ws.read_with(cx, |ws, cx| {
        ws.notice(cx).map(|n| n.text).unwrap_or_default()
    });
    assert_eq!(text, want);
    // One line, inside the status line: nothing climbs over the toolbar.
    let line = bounds(&mut win, "status-message");
    let toolbar_push = bounds(&mut win, "tb-push");
    assert!(
        line.top() >= toolbar_push.bottom(),
        "the message stays under the toolbar: {line:?} {toolbar_push:?}"
    );
    assert!(line.size.height < px_(24.0), "one line: {line:?}");
}
