//! The diff's bar folds a button behind the `...` only when it truly does not fit: each button is measured
//! on the text it shows (a hunk arrow is its glyph, not its menu row's words), so in a long language
//! (Russian) the bar keeps File View, Blame and Edit while it has the room for them. The language is
//! process-wide, so the test holds the exclusive lock and puts English back.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::{open, wait_until, NONE};
use gesture_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_i18n::Lang;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{px, AnyWindowHandle, Entity, Pixels, TestAppContext, VisualTestContext};

/// Every button the bar has over an unstaged diff, in bar order.
const ALL: [&str; 13] = [
    "file-view",
    "diff-view",
    "blame",
    "edit",
    "prev-hunk",
    "next-hunk",
    "mode-inline",
    "mode-split",
    "hunks",
    "ws",
    "wrap",
    "map",
    "encoding",
];

/// English again when the test ends, passed or not.
struct English;

impl Drop for English {
    fn drop(&mut self) {
        gitpoulpi_i18n::set(Lang::En);
    }
}

/// a.txt edited in two places (two hunks).
fn dirty() -> FixtureRepo {
    isolate_process_env();
    let body: String = (1..=40).map(|i| format!("line {i}\n")).collect();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", &body, "add a")
        .unwrap()
        .build();
    let edited = body
        .replace("line 2\n", "LINE 2\n")
        .replace("line 35\n", "LINE 35\n");
    std::fs::write(repo.root().join("a.txt"), edited).unwrap();
    repo
}

fn open_diff(cx: &mut TestAppContext, repo: &FixtureRepo) -> (AnyWindowHandle, Entity<Workspace>) {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).section_len(StatusSection::Unstaged)
        }) == 1
            && ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_working_changes())
    });
    let p = centre(cx, window, "wip-row-ufiles-0");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    settle(cx, window);
    (window, ws)
}

fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32, h: f32) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(w), px(h)));
    settle(cx, window);
    settle(cx, window);
}

/// Falsified: each button measured on its menu row again (the hunk arrows with their words): red, File
/// View, Blame and Edit fold while the bar has room for them.
#[gpui_kit::test]
fn the_diff_bar_folds_a_button_only_when_it_does_not_fit(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let _english = English;
    let repo = dirty();
    let (window, _ws) = open_diff(cx, &repo);
    gitpoulpi_i18n::set(Lang::Ru);

    // Wide: every button is on the bar; their drawn widths.
    resize(cx, window, 3200.0, 900.0);
    let widths: Vec<(&str, Pixels)> = ALL
        .iter()
        .map(|id| {
            let b = bounds(cx, window, &format!("view-bar-{id}"));
            (*id, b.size.width)
        })
        .collect();

    // At a narrower width, a button is behind the `...` only when the room left on the bar is less than
    // it takes; the bar's padding is 6 px, its gap 4 px.
    for w in [1400.0, 1250.0, 1100.0] {
        resize(cx, window, w, 900.0);
        let bar = bounds(cx, window, "view-bar-row");
        let more = bounds(cx, window, "view-bar-more");
        let free = bar.right() - px(6.0) - more.right();
        let hidden: Vec<(&str, Pixels)> = widths
            .iter()
            .filter(|(id, _)| !drawn(cx, window, &format!("view-bar-{id}")))
            .copied()
            .collect();
        if let Some(widest) = hidden.iter().map(|(_, w)| *w).max() {
            assert!(
                free < widest + px(4.0) + px(1.0),
                "at {w} px: {free:?} free on the bar, yet {hidden:?} behind the `...`"
            );
        }
        if w == 1400.0 {
            for id in ["file-view", "blame", "edit"] {
                assert!(
                    drawn(cx, window, &format!("view-bar-{id}")),
                    "at 1400 px, {id} is on the bar ({free:?} free, {hidden:?} hidden)"
                );
            }
        }
    }
}
