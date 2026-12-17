//! The vim-style count prefix through the real window (the terminal UI's `pending_count`): `3` then `j`
//! moves the Log's selection three rows, `1` `2` `k` twelve up, a count is spent by the key after it, and
//! `2` then Down works as `2j`.

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{Entity, TestAppContext};

fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    for n in 0..20 {
        git_commit(&repo, "f.txt", &format!("{n}\n"), &format!("change {n}"));
    }
    repo
}

fn row(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_row())
}

#[gpui_kit::test]
fn a_count_before_j_or_down_moves_that_many_log_rows_and_is_spent_by_the_next_key(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 15);
    press(cx, window, "home");
    let top = row(cx, &ws);
    press(cx, window, "3 j");
    assert_eq!(row(cx, &ws), top + 3, "3j moves three rows");
    press(cx, window, "j");
    assert_eq!(
        row(cx, &ws),
        top + 4,
        "the count was spent: a bare j moves one"
    );
    press(cx, window, "2 down");
    assert_eq!(row(cx, &ws), top + 6, "2 then Down moves two rows");
    press(cx, window, "1 0 k");
    assert_eq!(row(cx, &ws), top, "10k moves ten rows up (to the top)");
    press(cx, window, "0 j");
    assert_eq!(
        row(cx, &ws),
        top + 1,
        "a bare 0 starts no count: j moves one row"
    );
}
