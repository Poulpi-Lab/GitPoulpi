//! The commit details pane with real gestures: a double click on the author, the date or the message
//! opens the Amend dialog like the terminal UI's, a single click does not; the message is one plain
//! area (no nested box).

mod commit_ops_common;
mod gesture_common;

use commit_ops_common::*;
use gesture_common::*;
use gitpoulpi_desktop::history::reword;
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use gpui_kit::TestAppContext;

fn linear() -> FixtureRepo {
    gitpoulpi_testkit::isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("one.txt", "1\n", "one")
        .unwrap()
        .commit_file("two.txt", "2\n", "two\n\nthe body of two")
        .unwrap()
        .build()
}

fn amend_open(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| reword::current(cx)).is_some()
}

#[gpui_kit::test]
fn a_double_click_on_the_author_the_date_or_the_message_opens_amend_a_single_click_does_not(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 3);
    select(cx, &ws, oid_of_head(&repo));
    wait_until(cx, "the details", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_commit())
    });
    for sel in ["detail-author", "detail-date", "detail-message"] {
        let p = left_of(cx, window, sel, 12.0);
        click_at(cx, window, p, NONE);
        assert!(!amend_open(cx), "a single click on {sel} opens nothing");
        double_click_at(cx, window, p);
        assert!(amend_open(cx), "a double click on {sel} opens Amend");
        let scope = cx
            .update(|cx| reword::current(cx))
            .unwrap()
            .read_with(cx, |v, _| v.scope());
        use gitpoulpi_app::palette::vocab::reword_ui::AmendScope as S;
        let want = match sel {
            // The dialog keeps its whole scope for a property (the caret goes to the field).
            "detail-author" | "detail-date" => S::All,
            _ => S::Message,
        };
        assert_eq!(scope, want, "{sel}");
        press(cx, window, "escape");
        cx.run_until_parked();
        assert!(!amend_open(cx), "closed again after {sel}");
    }
}
