//! The Blame view with real gestures: the gutter per hunk (author with avatar and age, summary, short id
//! and date, shown once per run of lines, a rule under each run), the heat and author strips, hover and
//! click on a gutter entry, the keyboard, and a narrow annotation column that never spills.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::{notice, open_log, press, remember_all, run, select, NONE};
use gesture_common::*;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::file_views::insight::InsightPanel;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

fn wait_until(
    cx: &mut TestAppContext,
    what: &str,
    mut done: impl FnMut(&mut TestAppContext) -> bool,
) {
    commit_ops_common::wait_until(cx, what, |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(60));
        done(cx)
    });
}

fn commit_as(repo: &FixtureRepo, who: &str, date: &str, text: &str, message: &str) {
    std::fs::write(repo.root().join("f.txt"), text).unwrap();
    repo.git(&["add", "--", "f.txt"]);
    let name = format!("user.name={who}");
    let email = format!("user.email={}@example.com", who.to_lowercase());
    let date = format!("--date={date}T12:00:00");
    repo.git(&[
        "-c", &name, "-c", &email, "commit", "-q", &date, "-m", message,
    ]);
}

/// Hunks: lines 1-3 Ada (2020), line 4 Ben (2021), lines 5-6 Ada (2022).
fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    commit_as(
        &repo,
        "Ada",
        "2020-01-01",
        "one\ntwo\nthree\nfour\n",
        "Ada writes the first lines of the file",
    );
    commit_as(
        &repo,
        "Ben",
        "2021-01-01",
        "one\ntwo\nthree\nFOUR\n",
        "Ben shouts four",
    );
    commit_as(
        &repo,
        "Ada",
        "2022-01-01",
        "one\ntwo\nthree\nFOUR\nfive\nsix\n",
        "Ada adds five and six",
    );
    repo
}

pub(crate) fn open_blame(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
) -> (AnyWindowHandle, Entity<Workspace>, Entity<InsightPanel>) {
    let (window, ws) = open_log(cx, repo, 4);
    remember_all(cx, &ws);
    select(cx, &ws, commit_ops_common::oid_of_head(repo));
    commit_ops_common::select_commit_file(cx, &ws, "f.txt");
    run(cx, window, "palette.blame");
    wait_until(cx, "the blame", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.insight_view()
                .is_some_and(|i| i.read(cx).blame_state().is_some())
        })
    });
    let panel = ws
        .read_with(cx, |ws, _| ws.insight_view().cloned())
        .unwrap();
    settle(cx, window);
    (window, ws, panel)
}

/// The Blame's title is the title alone: its Enter hint (the terminal UI's `  Enter: go to commit`) is the
/// tooltip of an info icon right after it.
///
/// Falsified: with the hint drawn as text at the row's right end, `insight-hint` shows no tooltip.
#[gpui_kit::test]
fn the_blame_titles_enter_hint_is_an_info_icons_tooltip(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws, _panel) = open_blame(cx, &repo);
    let title = bounds(cx, window, "insight-title-text");
    let icon = bounds(cx, window, "insight-hint");
    assert!(
        icon.left() >= title.right() && icon.left() - title.right() < gpui_kit::px(12.0),
        "right after the title: {icon:?} / {title:?}"
    );
    assert_eq!(
        rest_tooltip(cx, window, "insight-hint").as_deref(),
        Some(gitpoulpi_i18n::msg::file_panel::GOTO_COMMIT.get().trim())
    );
}

#[gpui_kit::test]
fn the_gutter_shows_each_hunk_once_laid_out_like_the_terminal_ui(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws, panel) = open_blame(cx, &repo);
    // Lines 0..3 are Ada's 3-line hunk: author and age, summary, short id and date, one row each.
    for ix in 0..3 {
        assert!(
            drawn(cx, window, &format!("blame-ann-text-{ix}")),
            "row {ix} of a three-line hunk has its own annotation line"
        );
    }
    // Line 3 is Ben's one-line hunk: one compact line. Lines 4 and 5 are Ada's 2-line hunk: author row, summary row.
    for ix in 3..6 {
        assert!(
            drawn(cx, window, &format!("blame-ann-text-{ix}")),
            "row {ix}"
        );
    }
    // The strips sit between the code and the annotation, in the terminal UI's order.
    let b = |cx: &mut TestAppContext, sel: &str| {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        let sel: &'static str = Box::leak(sel.to_string().into_boxed_str());
        v.debug_bounds(sel).unwrap_or_else(|| panic!("{sel}"))
    };
    let (code, handle, heat, bar, ann) = (
        b(cx, "blame-code-1"),
        b(cx, "blame-handle-1"),
        b(cx, "blame-heat-1"),
        b(cx, "blame-bar-1"),
        b(cx, "blame-ann-1"),
    );
    assert!(
        code.right() <= handle.left() + gpui_kit::px(0.5),
        "{code:?} {handle:?}"
    );
    assert!(handle.right() <= heat.left() + gpui_kit::px(0.5));
    assert!(heat.right() <= bar.left() + gpui_kit::px(0.5));
    assert!(bar.right() <= ann.left() + gpui_kit::px(0.5));
    // The avatars (on by default) are drawn on a hunk's first row, once.
    assert!(
        drawn(cx, window, "log-avatar-initials-0") || drawn(cx, window, "log-avatar-identicon-0"),
        "the first row of a hunk has the author's avatar"
    );
    assert!(!drawn(cx, window, "log-avatar-initials-1"), "once per hunk");
    let _ = panel;
}

#[gpui_kit::test]
fn a_click_on_a_gutter_entry_selects_and_shows_the_card_a_double_click_goes_to_the_commit(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws, panel) = open_blame(cx, &repo);
    let p = centre(cx, window, "blame-ann-1");
    click_at(cx, window, p, NONE);
    assert_eq!(panel.read_with(cx, |p, _| p.cursor()), 1);
    assert!(panel.read_with(cx, |p, _| p.card_open()), "details shown");
    let p = centre(cx, window, "blame-ann-3");
    double_click_at(cx, window, p);
    wait_until(cx, "the Log shows the commit", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.insight_view().is_none() && ws.log.read(cx).selected_commit().is_some()
        })
    });
    let want = repo
        .git(&["log", "--format=%H", "--grep=Ben shouts four"])
        .trim()
        .to_string();
    let got = ws.read_with(cx, |ws, cx| {
        ws.log.read(cx).selected_commit().unwrap().to_hex()
    });
    assert_eq!(got, want, "the double click went to Ben's commit");
}

#[gpui_kit::test]
fn hovering_a_gutter_entry_tints_its_hunk_and_opens_the_card_after_a_moment(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, _ws, panel) = open_blame(cx, &repo);
    let p = centre(cx, window, "blame-ann-4");
    {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_mouse_move(p, None, NONE);
        v.run_until_parked();
    }
    assert!(
        panel.read_with(cx, |p, _| p.card_hunk()).is_none(),
        "not at once"
    );
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(700));
    cx.run_until_parked();
    assert_eq!(
        panel.read_with(cx, |p, _| p.card_hunk()),
        Some(2),
        "the card of the hovered hunk"
    );
    // Leaving closes it.
    {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_mouse_move(
            gpui_kit::point(gpui_kit::px(2.0), gpui_kit::px(2.0)),
            None,
            NONE,
        );
        v.run_until_parked();
    }
    assert!(panel.read_with(cx, |p, _| p.card_hunk()).is_none());
}

#[gpui_kit::test]
fn the_keys_walk_the_lines_and_enter_goes_to_the_commit(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws, panel) = open_blame(cx, &repo);
    press(cx, window, "down");
    press(cx, window, "down");
    press(cx, window, "down");
    assert_eq!(panel.read_with(cx, |p, _| p.cursor()), 3);
    press(cx, window, "enter");
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, _| ws.insight_view().is_none())
    });
    let _ = notice;
}

#[gpui_kit::test]
fn the_blame_title_names_the_enter_key_and_the_heat_legend_follows_it(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws, panel) = open_blame(cx, &repo);
    let text = panel.read_with(cx, |p, _| p.header_title());
    assert!(
        text.starts_with("Blame - f.txt @ ") && text.ends_with("  Enter: go to commit"),
        "{text:?}"
    );
    // Drawn: the title sits in the header bar.
    let title = bounds(cx, window, "insight-title-text");
    assert!(title.size.width > gpui_kit::px(100.0), "{title:?}");
    // Plain, in the focused border's colour, as the terminal UI's border title.
    assert!(!crate::gesture_common::is_bold(
        cx,
        window,
        "insight-title-text"
    ));
    let skin = crate::gesture_common::window_skin(cx);
    assert_eq!(
        crate::gesture_common::text_color_of(cx, window, "insight-title-text"),
        skin.border_focused
    );
    let bar = bounds(cx, window, "insight-title");
    assert!(
        title.right() <= bar.right() && title.origin.y >= bar.origin.y,
        "{title:?} in {bar:?}"
    );
}

/// The title row of a Blame on a long path, at several window widths: the title, the legend (when drawn),
/// the Enter hint (when drawn) and the close cross never overlap and stay in the row; the title comes first,
/// is the one cut short and never goes; the hint is there whenever the title's start fits beside it.
///
/// Falsified: the legend laid over the row's middle again (`absolute().inset_0()`, centred): red at the
/// wide widths; the hint kept whatever the width (the title squeezed to nothing): red at the narrow ones.
#[gpui_kit::test]
fn the_blame_title_row_never_overlaps_at_any_width(cx: &mut TestAppContext) {
    let dir = "crates/gitpoulpi-tui/src/rewrite_view/tests";
    let path = format!("{dir}/size.rs");
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    std::fs::create_dir_all(repo.root().join(dir)).unwrap();
    for (i, text) in ["one\n", "one\ntwo\n"].iter().enumerate() {
        std::fs::write(repo.root().join(&path), text).unwrap();
        repo.git(&["add", "--", &path]);
        repo.git(&["commit", "-q", "-m", &format!("size {i}")]);
    }
    let (window, ws) = open_log(cx, &repo, 2);
    remember_all(cx, &ws);
    select(cx, &ws, commit_ops_common::oid_of_head(&repo));
    commit_ops_common::select_commit_file(cx, &ws, &path);
    run(cx, window, "palette.blame");
    wait_until(cx, "the blame", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.insight_view()
                .is_some_and(|i| i.read(cx).blame_state().is_some())
        })
    });
    let mut legend_seen = false;
    for w in [2400.0, 1920.0, 1500.0, 1280.0, 1024.0, 800.0, 640.0, 520.0] {
        let v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(gpui_kit::px(w), gpui_kit::px(800.0)));
        v.run_until_parked();
        settle(cx, window);
        let bar = bounds(cx, window, "insight-title");
        // The title, the Enter hint's info icon right after it (at every width: it is small), the legend
        // when there is room, the cross.
        let mut parts = vec![
            ("title", bounds(cx, window, "insight-title-text")),
            ("hint", bounds(cx, window, "insight-hint")),
        ];
        if drawn(cx, window, "insight-legend") {
            legend_seen = true;
            parts.push(("legend", bounds(cx, window, "insight-legend")));
        }
        parts.push(("close", bounds(cx, window, "insight-close")));
        for (name, b) in &parts {
            assert!(
                b.left() >= bar.left() && b.right() <= bar.right() + gpui_kit::px(0.5),
                "{w}: {name} {b:?} out of the row {bar:?}"
            );
        }
        // Left to right in this order, each one ending before the next one starts.
        for pair in parts.windows(2) {
            let ((a, ab), (b, bb)) = (pair[0], pair[1]);
            assert!(
                ab.right() <= bb.left(),
                "{w}: {a} {ab:?} runs into {b} {bb:?}"
            );
        }
        // The title's start is always there.
        assert!(
            parts[0].1.size.width > gpui_kit::px(60.0),
            "{w}: the title is cut, never gone: {:?}",
            parts[0].1
        );
    }
    assert!(legend_seen, "the legend is drawn when there is room");
}

#[gpui_kit::test]
fn a_narrow_annotation_column_keeps_its_text_inside_it(cx: &mut TestAppContext) {
    let repo = repo();
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    gitpoulpi_config::set_in_file(
        &gitpoulpi_config::ConfigPaths::for_dir(prefs.path()).config_file(),
        "ui.blame_width",
        &gitpoulpi_config::MIN_BLAME_WIDTH.to_string(),
    )
    .unwrap();
    let (window, ws) = commit_ops_common::open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 4
    });
    run(cx, window, "palette.focus_log");
    remember_all(cx, &ws);
    select(cx, &ws, commit_ops_common::oid_of_head(&repo));
    commit_ops_common::select_commit_file(cx, &ws, "f.txt");
    run(cx, window, "palette.blame");
    wait_until(cx, "the blame", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.insight_view()
                .is_some_and(|i| i.read(cx).blame_state().is_some())
        })
    });
    settle(cx, window);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    for ix in 0..6usize {
        let ann = v
            .debug_bounds(Box::leak(format!("blame-ann-{ix}").into_boxed_str()))
            .unwrap();
        if let Some(text) =
            v.debug_bounds(Box::leak(format!("blame-ann-text-{ix}").into_boxed_str()))
        {
            assert!(
                text.right() <= ann.right() + gpui_kit::px(0.5)
                    && text.left() >= ann.left() - gpui_kit::px(0.5),
                "row {ix}: text {text:?} spills out of {ann:?}"
            );
        }
        let code = v
            .debug_bounds(Box::leak(format!("blame-code-{ix}").into_boxed_str()))
            .unwrap();
        assert!(
            code.right() <= ann.left() + gpui_kit::px(8.0) || ann.left() < code.left(),
            "row {ix} code under annotation"
        );
    }
}

/// The border of the annotation column is a handle: dragging it sets the column's width within the
/// limits, as the terminal UI's does (the annotation is on the right by default, so left is wider).
#[gpui_kit::test]
fn dragging_the_annotation_border_sets_the_columns_width_within_its_limits(
    cx: &mut TestAppContext,
) {
    use gpui_kit::{point, px};
    let repo = repo();
    let (window, _ws, panel) = open_blame(cx, &repo);
    let start = panel.read_with(cx, |p, _| p.annotation_cols());
    // Away from the code is wider: right when the column is on the left, left when it is on the right.
    let sign = if panel.read_with(cx, |p, _| p.annotation_on_left()) {
        1.0
    } else {
        -1.0
    };
    // The test window is narrow (the column already fills it): narrower first, then wider again.
    let at = centre(cx, window, "blame-handle-1");
    drag(cx, window, at, point(at.x - px(100.0 * sign), at.y));
    settle(cx, window);
    let narrower = panel.read_with(cx, |p, _| p.annotation_cols());
    assert!(narrower < start, "{start} -> {narrower}");
    let at = centre(cx, window, "blame-handle-1");
    drag(cx, window, at, point(at.x + px(40.0 * sign), at.y));
    settle(cx, window);
    let wider = panel.read_with(cx, |p, _| p.annotation_cols());
    assert!(wider > narrower, "{narrower} -> {wider}");
    // Far past the window either way: never out of the schema's range, never a panic.
    let at = centre(cx, window, "blame-handle-1");
    drag(cx, window, at, point(px(25000.0 * sign), at.y));
    settle(cx, window);
    let far = panel.read_with(cx, |p, _| p.annotation_cols());
    assert!(
        far <= gitpoulpi_config::MAX_BLAME_WIDTH && far >= wider,
        "{far}"
    );
    let at = centre(cx, window, "blame-handle-1");
    drag(cx, window, at, point(px(25000.0 * -sign), at.y));
    settle(cx, window);
    assert_eq!(
        panel.read_with(cx, |p, _| p.annotation_cols()),
        gitpoulpi_config::MIN_BLAME_WIDTH
    );
}

/// The width the border was left at is kept in `ui.blame_width` (what the terminal UI keeps), by the drag
/// and by the keys.
#[gpui_kit::test]
fn the_annotation_width_is_saved_when_the_border_is_released_and_by_the_keys(
    cx: &mut TestAppContext,
) {
    use gpui_kit::{point, px};
    let repo = repo();
    let (window, _ws, panel) = open_blame(cx, &repo);
    let saved = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            gitpoulpi_desktop::prefs::PrefsStore::get(cx)
                .common()
                .ui
                .blame_width_clamped()
        })
    };
    let start = panel.read_with(cx, |p, _| p.annotation_cols());
    let sign = if panel.read_with(cx, |p, _| p.annotation_on_left()) {
        1.0
    } else {
        -1.0
    };
    let at = centre(cx, window, "blame-handle-1");
    drag(cx, window, at, point(at.x - px(100.0 * sign), at.y));
    settle(cx, window);
    let narrower = panel.read_with(cx, |p, _| p.annotation_cols());
    assert!(narrower < start, "{start} -> {narrower}");
    assert_eq!(saved(cx), narrower, "the release saved the width");
    // The keys: a step wider is saved as well.
    commit_ops_common::press(cx, window, ">");
    let wider = panel.read_with(cx, |p, _| p.annotation_cols());
    assert!(wider > narrower, "{narrower} -> {wider}");
    assert_eq!(saved(cx), wider);
}
