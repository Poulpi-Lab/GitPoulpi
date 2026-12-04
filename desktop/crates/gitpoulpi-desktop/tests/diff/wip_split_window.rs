//! The WIP pane's two boxes share the room between the Path / Tree row and the commit form in halves, as
//! the terminal UI's (`pty_wip_split`), and a stopped merge fills the form with git's merge message
//! (`pty_merge_message`), by real gestures on the drawn elements.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::{answer, dialog_open, open, open_log, wait_until, NONE};
use gesture_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_core::domain::OperationState;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{px, AnyWindowHandle, Bounds, Entity, Pixels, TestAppContext};

type Opened = (AnyWindowHandle, Entity<Workspace>);

const U: StatusSection = StatusSection::Unstaged;
const S: StatusSection = StatusSection::Staged;
/// A folded box: its 26 px header and its two borders (zoom 100%).
const FOLDED: f32 = 28.0;
/// An open box keeps its header and one 24 px row.
const OPEN_MIN: f32 = FOLDED + 24.0;

/// Six committed files: `u.txt` edited and left unstaged, `s1.txt`..`s5.txt` edited and staged.
fn one_and_five() -> FixtureRepo {
    isolate_process_env();
    let mut b = FixtureRepoBuilder::new().unwrap().with_initial().unwrap();
    for f in ["u.txt", "s1.txt", "s2.txt", "s3.txt", "s4.txt", "s5.txt"] {
        b = b.commit_file(f, "x\n", &format!("add {f}")).unwrap();
    }
    let repo = b.build();
    for f in ["u.txt", "s1.txt", "s2.txt", "s3.txt", "s4.txt", "s5.txt"] {
        std::fs::write(repo.root().join(f), "y\n").unwrap();
    }
    repo.git(&["add", "s1.txt", "s2.txt", "s3.txt", "s4.txt", "s5.txt"]);
    repo
}

fn len(cx: &mut TestAppContext, ws: &Entity<Workspace>, s: StatusSection) -> usize {
    ws.read_with(cx, |ws, cx| ws.right.read(cx).section_len(s))
}

fn wait_counts(cx: &mut TestAppContext, ws: &Entity<Workspace>, un: usize, st: usize) {
    wait_until(cx, "the working changes", |cx| {
        len(cx, ws, U) == un
            && len(cx, ws, S) == st
            && ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_working_changes())
    });
}

fn open_wip(cx: &mut TestAppContext, repo: &FixtureRepo, un: usize, st: usize) -> Opened {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let opened = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    wait_counts(cx, &opened.1, un, st);
    settle(cx, opened.0);
    opened
}

fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32, h: f32) {
    let v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(w), px(h)));
    v.run_until_parked();
    settle(cx, window);
}

fn boxes(cx: &mut TestAppContext, window: AnyWindowHandle) -> (Bounds<Pixels>, Bounds<Pixels>) {
    (
        bounds(cx, window, "wip-box-unstaged"),
        bounds(cx, window, "wip-box-staged"),
    )
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    let p = centre(cx, window, sel);
    click_at(cx, window, p, NONE);
    settle(cx, window);
}

fn row_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, s: StatusSection, path: &str) -> String {
    let ix = ws
        .read_with(cx, |ws, cx| ws.right.read(cx).all_row_paths(s))
        .iter()
        .position(|p| p == path)
        .unwrap_or_else(|| panic!("{path} is not a row"));
    let id = if s == U { "ufiles" } else { "sfiles" };
    format!("wip-row-{id}-{ix}")
}

/// Two open boxes are halves of the band, the odd pixel to the lower one.
fn assert_halves(cx: &mut TestAppContext, window: AnyWindowHandle, when: &str) {
    let (u, s) = boxes(cx, window);
    let (hu, hs) = (u.size.height.as_f32(), s.size.height.as_f32());
    assert!(
        hs >= hu && hs - hu <= 1.0,
        "halves, the odd pixel below ({when}): {hu} / {hs}"
    );
}

#[gpui_kit::test]
fn the_staged_header_stays_put_whatever_the_boxes_hold(cx: &mut TestAppContext) {
    let repo = one_and_five();
    let (window, ws) = open_wip(cx, &repo, 1, 5);
    resize(cx, window, 1400.0, 900.0);
    let head = bounds(cx, window, "wip-box-staged-title").top();
    let form = bounds(cx, window, "composer-box").top();
    assert_halves(cx, window, "1 / 5");

    // Unstage all by its button: 6 / 0.
    click(cx, window, "unstage-all");
    wait_counts(cx, &ws, 6, 0);
    settle(cx, window);
    assert_eq!(
        bounds(cx, window, "wip-box-staged-title").top(),
        head,
        "6 / 0"
    );
    assert_halves(cx, window, "6 / 0");

    // Drag u.txt onto the Staged box: 5 / 1.
    let r = row_of(cx, &ws, U, "u.txt");
    let from = centre(cx, window, &r);
    let to = centre(cx, window, "wip-box-staged");
    drag(cx, window, from, to);
    wait_counts(cx, &ws, 5, 1);
    settle(cx, window);
    assert_eq!(
        bounds(cx, window, "wip-box-staged-title").top(),
        head,
        "5 / 1"
    );
    assert_halves(cx, window, "5 / 1");
    assert_eq!(
        bounds(cx, window, "composer-box").top(),
        form,
        "the form stays"
    );

    // Each box scrolls inside: its list fills the box, whatever it holds.
    let (u, s) = boxes(cx, window);
    let (lu, ls) = (
        bounds(cx, window, "ufiles-area"),
        bounds(cx, window, "sfiles-area"),
    );
    assert!(
        within(&lu, &u) && within(&ls, &s),
        "the lists stay in their boxes"
    );
    assert!(
        s.bottom() - ls.bottom() <= px(2.0),
        "the one-row list still fills its half"
    );
}

#[gpui_kit::test]
fn a_folded_box_keeps_its_header_and_the_other_takes_the_rest(cx: &mut TestAppContext) {
    let repo = one_and_five();
    let (window, ws) = open_wip(cx, &repo, 1, 5);
    resize(cx, window, 1400.0, 900.0);
    let (u0, s0) = boxes(cx, window);
    let form = bounds(cx, window, "composer-box").top();

    // Fold Unstaged by its title: its header stays, Staged takes the rest down to the same bottom.
    click(cx, window, "wip-box-unstaged-title");
    assert!(ws.read_with(cx, |ws, cx| ws.right.read(cx).section_collapsed(U)));
    let (u, s) = boxes(cx, window);
    assert_eq!(u.size.height, px(FOLDED), "the folded box is its header");
    assert_eq!(u.top(), u0.top());
    assert_eq!(s.bottom(), s0.bottom(), "Staged takes the rest");
    assert!(s.top() < s0.top());
    assert!(drawn(cx, window, "wip-box-unstaged-title"));
    assert_eq!(
        bounds(cx, window, "composer-box").top(),
        form,
        "the form stays"
    );

    // Unfold, then fold Staged: Unstaged takes the rest.
    click(cx, window, "wip-box-unstaged-title");
    assert_halves(cx, window, "unfolded");
    click(cx, window, "wip-box-staged-title");
    let (u, s) = boxes(cx, window);
    assert_eq!(s.size.height, px(FOLDED), "the folded box is its header");
    assert_eq!(u.top(), u0.top());
    assert_eq!(s.bottom(), s0.bottom(), "the folded box sits on the form");
    assert_eq!(
        s.top() - u.bottom(),
        s0.top() - u0.bottom(),
        "the gap is kept"
    );
    assert_eq!(
        bounds(cx, window, "composer-box").top(),
        form,
        "the form stays"
    );
}

#[gpui_kit::test]
fn a_short_window_keeps_both_headers_and_a_row_each_and_folding_never_moves_the_form(
    cx: &mut TestAppContext,
) {
    let repo = one_and_five();
    let (window, ws) = open_wip(cx, &repo, 1, 5);
    let (w, h) = gitpoulpi_desktop::app::WINDOW_MIN;
    resize(cx, window, w.max(1100.0), h);
    let (u, s) = boxes(cx, window);
    for (name, b) in [("Unstaged", u), ("Staged", s)] {
        assert!(
            b.size.height >= px(OPEN_MIN - 0.5),
            "{name} keeps its header and a row: {:?}",
            b.size.height
        );
        assert!(b.bottom() <= px(h), "{name} is on screen");
    }
    assert!(u.bottom() <= s.top(), "the boxes do not overlap");
    for title in ["wip-box-unstaged-title", "wip-box-staged-title"] {
        let t = bounds(cx, window, title);
        assert!(t.bottom() <= px(h), "{title} is on screen");
    }
    let form = bounds(cx, window, "composer-box").top();
    for title in ["wip-box-unstaged-title", "wip-box-staged-title"] {
        click(cx, window, title);
        assert_eq!(
            bounds(cx, window, "composer-box").top(),
            form,
            "folding {title} does not move the form"
        );
        click(cx, window, title);
    }
    assert!(!ws.read_with(cx, |ws, cx| ws.right.read(cx).section_collapsed(S)));
    assert_eq!(bounds(cx, window, "composer-box").top(), form);
}

// -- the merge message ----------------------------------------------------------------------------------

fn summary(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> String {
    ws.read_with(cx, |ws, cx| ws.right.read(cx).summary_text(cx))
}

fn wait_merge(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    wait_until(cx, "the stopped merge", |cx| {
        ws.read_with(cx, |ws, cx| {
            matches!(ws.operation(), Some(OperationState::Merge { .. }))
                && ws.right.read(cx).conflict_count() == 1
        })
    });
}

fn abort_by_banner(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) {
    click(cx, window, "op-abort");
    assert!(dialog_open(cx, window), "Abort asks first");
    answer(cx, window, 0);
    wait_until(cx, "the merge aborted", |cx| {
        ws.read_with(cx, |ws, _| ws.operation().is_none())
    });
}

/// Lets a few refreshes land (the form is read again on each).
fn refreshes(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..8 {
        settle(cx, window);
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[gpui_kit::test]
fn a_conflicting_merge_fills_the_form_with_gits_message_and_abort_clears_it(
    cx: &mut TestAppContext,
) {
    let repo = crate::gesture_merge_window::conflicting_merge();
    let (window, ws) = open_log(cx, &repo, 3);
    wait_merge(cx, &ws);
    wait_until(cx, "git's merge message in the form", |cx| {
        summary(cx, &ws) == "Merge branch 'side'"
    });
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.right.read(cx).description_text(cx)),
        "",
        "the conflict list (comment lines) is left out"
    );
    // The stopped merge has the same two halves.
    settle(cx, window);
    assert_halves(cx, window, "merge with conflicts");
    abort_by_banner(cx, window, &ws);
    wait_until(cx, "the untouched message cleared", |cx| {
        summary(cx, &ws).is_empty()
    });
}

#[gpui_kit::test]
fn typed_text_is_never_replaced_nor_cleared_by_the_merge(cx: &mut TestAppContext) {
    // A merge that will conflict, not started yet; an untracked file gives the WIP row its form.
    let repo = crate::gesture_merge_window::conflicting_merge();
    repo.git(&["merge", "--abort"]);
    std::fs::write(repo.root().join("notes.txt"), "n\n").unwrap();
    let (window, ws) = open_log(cx, &repo, 3);
    wait_counts(cx, &ws, 1, 0);
    settle(cx, window);
    click(cx, window, "composer-summary");
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_input("my words");
    v.run_until_parked();
    assert_eq!(summary(cx, &ws), "my words");

    assert!(
        repo.try_git(&["merge", "side"]).is_none(),
        "the merge stops"
    );
    wait_merge(cx, &ws);
    refreshes(cx, window);
    assert_eq!(summary(cx, &ws), "my words", "typed text is kept");
    abort_by_banner(cx, window, &ws);
    refreshes(cx, window);
    assert_eq!(summary(cx, &ws), "my words", "and not cleared at the end");

    // A fill the user edited is theirs too: the abort keeps it.
    click(cx, window, "composer-summary");
    for _ in 0.."my words".len() {
        commit_ops_common::press(cx, window, "backspace");
    }
    assert_eq!(summary(cx, &ws), "");
    assert!(
        repo.try_git(&["merge", "side"]).is_none(),
        "the merge stops"
    );
    wait_merge(cx, &ws);
    wait_until(cx, "the merge message in the emptied form", |cx| {
        summary(cx, &ws) == "Merge branch 'side'"
    });
    click(cx, window, "composer-summary");
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_input(" (edited)");
    v.run_until_parked();
    let edited = summary(cx, &ws);
    assert!(edited.contains("(edited)"), "{edited}");
    abort_by_banner(cx, window, &ws);
    refreshes(cx, window);
    assert_eq!(summary(cx, &ws), edited, "an edited fill is kept");
}
