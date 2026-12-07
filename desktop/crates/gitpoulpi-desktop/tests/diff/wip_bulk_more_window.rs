//! A working-changes box too narrow for its bulk button folds it into a `⋯` whose menu runs the same
//! action, as the terminal UI's (`status_bulk_button_layout`): at 960 x 700 in German neither "Alle
//! Änderungen stagen" nor its unstage twin runs over the box's frame. The language is process-wide, so the
//! test holds the exclusive lock and puts English back.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::{open, wait_until, NONE};
use gesture_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_i18n::Lang;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AppContext as _, TestAppContext, VisualTestContext};

#[gpui_kit::test]
fn a_bulk_button_without_room_becomes_a_more_button_with_the_same_action(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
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
    std::fs::write(repo.root().join("a.txt"), "a2\n").unwrap();
    std::fs::write(repo.root().join("b.txt"), "b2\n").unwrap();
    repo.git(&["add", "b.txt"]);
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    let len =
        |cx: &mut TestAppContext, s| ws.read_with(cx, |ws, cx| ws.right.read(cx).section_len(s));
    wait_until(cx, "the working changes", |cx| {
        len(cx, StatusSection::Unstaged) == 1 && len(cx, StatusSection::Staged) == 1
    });
    // Wide and in English: both labels fit.
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(1600.0), gpui_kit::px(900.0)));
    settle(cx, window);
    settle(cx, window);
    assert!(drawn(cx, window, "stage-all") && drawn(cx, window, "unstage-all"));
    assert!(!drawn(cx, window, "stage-all-more"));

    // 960 x 700 in German: each folds into its `⋯`, inside the box.
    gitpoulpi_i18n::set(Lang::De);
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(960.0), gpui_kit::px(700.0)));
    settle(cx, window);
    settle(cx, window);
    let folded = ["stage-all-more", "unstage-all-more"].map(|id| drawn(cx, window, id));
    let plain = ["stage-all", "unstage-all"].map(|id| drawn(cx, window, id));
    let boxed = bounds(cx, window, "wip-box-unstaged");
    let more = folded[0].then(|| bounds(cx, window, "stage-all-more"));
    gitpoulpi_i18n::set(Lang::En);
    assert_eq!(
        folded,
        [true, true],
        "both bulk buttons fold into their `⋯`"
    );
    assert_eq!(plain, [false, false]);
    let more = more.unwrap();
    assert!(
        more.right() <= boxed.right(),
        "the `⋯` stays inside the box"
    );

    // Its menu holds the bulk action, which stages everything.
    let at = centre(cx, window, "stage-all-more");
    click_at(cx, window, at, NONE);
    let at = centre(cx, window, "ref-menu-row-0");
    click_at(cx, window, at, NONE);
    wait_until(cx, "all staged", |cx| len(cx, StatusSection::Unstaged) == 0);
}
