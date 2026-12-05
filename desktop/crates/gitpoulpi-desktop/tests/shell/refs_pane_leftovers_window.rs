//! What the Refs pane shows that the terminal UI shows: the remotes badge of a branch with extra push
//! targets (and the click that edits them) and the "(none)" line of an empty section.

use crate::gesture_common::{bounds, click_at, drag, drawn};
use crate::refs_ops_common;
use crate::repo_ops_common;

use gitpoulpi_i18n::msg::multi_remote as mr;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{TestAppContext, VisualTestContext};
use refs_ops_common::*;

fn drawn_any(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    prefix: &str,
    base: usize,
) -> Option<usize> {
    frames(cx, window, 3);
    let mut v = VisualTestContext::from_window(window, cx);
    (0..40).find(|i| {
        let sel: &'static str = Box::leak(format!("{prefix}{}", base + i).into_boxed_str());
        v.debug_bounds(sel).is_some()
    })
}

#[gpui_kit::test]
fn a_branch_with_extra_push_targets_carries_the_remotes_badge_that_edits_them(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let other = repo.root().parent().unwrap().join("gitlab.git");
    repo.git(&["init", "--bare", &other.to_string_lossy()]);
    repo.git(&["remote", "add", "gitlab", &other.to_string_lossy()]);
    repo.git(&["config", "--add", "branch.main.gitpoulpi-push-to", "gitlab"]);
    let (window, ws) = open(cx, &repo);
    wait_until(cx, "the badge's data", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs.read(cx).multi_remote_targets().contains_key("main")
        })
    });
    // The words, from the shared rules: the count of remotes, the glyph, the health.
    let targets = ws.read_with(cx, |ws, cx| {
        ws.refs
            .read(cx)
            .multi_remote_targets()
            .remove("main")
            .unwrap()
    });
    let narrow = gitpoulpi_app::multi_remote::narrow_form(&targets);
    assert!(
        narrow.starts_with(gitpoulpi_app::multi_remote::GLYPH),
        "{narrow}"
    );
    let tip = gitpoulpi_app::multi_remote::tooltip_lines("main", &targets);
    assert_eq!(tip[0], mr::tip_title("main"));
    assert_eq!(tip.last().unwrap(), mr::TIP_OPEN_HINT.get());
    // The Log's ref pill carries the badge too (the terminal's `ref_pill_spans`), the compact `⇉N`.
    // A narrow Ref column has no room for it (the name keeps its room): a real drag of the column's edge
    // narrows it, and widening it again brings the badge.
    let from = bounds(cx, window, "log-handle-0").center();
    drag(
        cx,
        window,
        from,
        from - gpui_kit::point(gpui_kit::px(150.0), gpui_kit::px(0.0)),
    );
    assert!(
        !drawn(cx, window, "log-remotes-badge"),
        "no room for the badge in a narrow column"
    );
    let from = bounds(cx, window, "log-handle-0").center();
    drag(
        cx,
        window,
        from,
        from + gpui_kit::point(gpui_kit::px(200.0), gpui_kit::px(0.0)),
    );
    assert!(
        drawn(cx, window, "log-remotes-badge"),
        "the Log pill draws the remotes badge"
    );
    // The badge is drawn on the branch's row; a click on it opens the remotes of the branch.
    let at = drawn_any(cx, window, "ref-badge-", 1_000_000).expect("the badge was drawn");
    let centre = bounds(cx, window, &format!("ref-badge-{}", 1_000_000 + at)).center();
    click_at(cx, window, centre, Default::default());
    wait_until(cx, "the remotes of the branch", |cx| {
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some()
    });
}

#[gpui_kit::test]
fn an_empty_section_says_none(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let (window, _ws) = repo_ops_common::open_plain(cx, &repo);
    // The repository has no tag: TAGS is shown, with the "(none)" line.
    let at = drawn_any(cx, window, "sec-none-", 0).expect("an empty section says so");
    let b = bounds(cx, window, &format!("sec-none-{at}"));
    assert!(b.size.height > gpui_kit::px(8.0));
}
