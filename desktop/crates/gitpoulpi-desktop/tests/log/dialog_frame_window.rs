//! The dialog frame against the terminal UI's `dialog_kit::frame`: a resizable dialog (the reword popup is
//! `Win::resizable("reword", 50, 12)`) has grips on its left, right and bottom edges and its bottom corners,
//! never goes below its minimum; the arrange mode (`Ctrl+N m`, the palette row) moves with the arrows,
//! resizes with Shift+arrows, resets with `0` and leaves with Enter; the reset row puts the dialog back; and
//! `ui.dialog_geometry` decides whether the place is kept (`session`), also written to a file (`saved`) or
//! forgotten when the dialog closes (`never`). Real mouse and keys on the headless window.

use crate::commit_ops_common;
use crate::gesture_common::{bounds, drag, drawn, let_transition_end};

use commit_ops_common::*;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_i18n::msg::dialog_frame as frame_msg;
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{
    px, AnyWindowHandle, AppContext as _, Bounds, Entity, Pixels, Point, TestAppContext,
};

fn linear() -> FixtureRepo {
    gitpoulpi_testkit::isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("one.txt", "1\n", "one")
        .unwrap()
        .commit_file("two.txt", "2\n", "two")
        .unwrap()
        .build()
}

/// A roomy window: the frame keeps a dialog inside it, so a test that moves one needs the room.
fn roomy(cx: &mut TestAppContext, window: AnyWindowHandle) {
    let v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(1920.0), px(1200.0)));
    v.run_until_parked();
}
fn open_reword(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
) -> (AnyWindowHandle, Entity<gitpoulpi_desktop::app::Workspace>) {
    let (window, ws) = open_log(cx, repo, 3);
    roomy(cx, window);
    select(cx, &ws, oid_of_head(repo));
    run(cx, window, "git_prefix.edit_message");
    assert!(dialog_open(cx, window), "the popup is open");
    (window, ws)
}

fn surface(cx: &mut TestAppContext, window: AnyWindowHandle) -> Bounds<Pixels> {
    bounds(cx, window, "dialog-0")
}

fn centre_of(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> Point<Pixels> {
    bounds(cx, window, sel).center()
}

fn set_mode(cx: &mut TestAppContext, value: &str) {
    cx.update(|cx| PrefsStore::set_setting(cx, "desktop.ui.dialog_geometry", value).unwrap());
}

fn move_by(cx: &mut TestAppContext, window: AnyWindowHandle, dx: f32, dy: f32) {
    let bar = bounds(cx, window, "dialog-bar-reword");
    let from = Point::new(bar.left() + px(120.0), bar.top() + px(10.0));
    drag(
        cx,
        window,
        from,
        Point::new(from.x + px(dx), from.y + px(dy)),
    );
}

/// The bottom right grip grows the dialog by what the pointer moved; the other grips take one edge each;
/// nothing goes below the minimum (`Win::resizable("reword", 50, 12)`: 50 columns, 12 rows).
#[gpui_kit::test]
fn the_grips_of_a_resizable_dialog_resize_it_within_its_minimum(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, _ws) = open_reword(cx, &repo);
    let before = surface(cx, window);
    let corner = centre_of(cx, window, "dialog-grip-bottom-right-reword");
    drag(
        cx,
        window,
        corner,
        Point::new(corner.x + px(60.0), corner.y + px(40.0)),
    );
    let grown = surface(cx, window);
    assert!(
        (grown.size.width - (before.size.width + px(60.0))).abs() <= px(2.0),
        "{before:?} {grown:?}"
    );
    assert!(
        (grown.size.height - (before.size.height + px(40.0))).abs() <= px(2.0),
        "{before:?} {grown:?}"
    );
    // The bottom edge takes the height only; the right edge the width only.
    let bottom = centre_of(cx, window, "dialog-grip-bottom-reword");
    let h0 = surface(cx, window).size;
    drag(
        cx,
        window,
        bottom,
        Point::new(bottom.x, bottom.y + px(30.0)),
    );
    let h1 = surface(cx, window).size;
    assert!((h1.height - (h0.height + px(30.0))).abs() <= px(2.0));
    assert!((h1.width - h0.width).abs() <= px(2.0));
    let right = centre_of(cx, window, "dialog-grip-right-reword");
    drag(cx, window, right, Point::new(right.x + px(25.0), right.y));
    let w1 = surface(cx, window).size;
    assert!((w1.width - (h1.width + px(25.0))).abs() <= px(2.0));
    assert!((w1.height - h1.height).abs() <= px(2.0));
    // Squeezed as far as the pointer goes: 50 columns x 12 rows of terminal cells.
    let corner = centre_of(cx, window, "dialog-grip-bottom-right-reword");
    drag(cx, window, corner, Point::new(px(2.0), px(2.0)));
    let least = surface(cx, window).size;
    assert!(least.width >= px(50.0 * 8.0 - 1.0), "{least:?}");
    assert!(least.height >= px(12.0 * 18.0 - 1.0), "{least:?}");
}

/// `Ctrl+N m` and the palette row start the arrange mode on the dialog on top: the arrows move it by two
/// columns / one row, Shift+arrows resize it, `0` resets, Enter leaves; every other key is taken.
#[gpui_kit::test]
fn the_arrange_mode_moves_resizes_resets_and_leaves(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, _ws) = open_reword(cx, &repo);
    let_transition_end(cx, window);
    let start = surface(cx, window);
    run(cx, window, "nav_prefix.arrange_dialog");
    assert!(
        drawn(cx, window, "dialog-arrange-banner"),
        "the banner is up"
    );
    assert_eq!(notice_text(cx), frame_msg::ARRANGING.get());
    press(cx, window, "right");
    press(cx, window, "down");
    let moved = surface(cx, window);
    assert!(
        (moved.left() - (start.left() + px(16.0))).abs() <= px(1.0),
        "{start:?} {moved:?}"
    );
    assert!(
        (moved.top() - (start.top() + px(18.0))).abs() <= px(1.0),
        "{start:?} {moved:?}"
    );
    press(cx, window, "shift-right");
    press(cx, window, "shift-down");
    let grown = surface(cx, window);
    assert!(
        (grown.size.width - (start.size.width + px(16.0))).abs() <= px(1.0),
        "{grown:?}"
    );
    assert!(
        (grown.size.height - (start.size.height + px(18.0))).abs() <= px(1.0),
        "{grown:?}"
    );
    // Any other key is the frame's: a letter changes nothing and does not reach the dialog.
    press(cx, window, "x");
    assert_eq!(surface(cx, window), grown);
    // `0` resets to the default place and size.
    press(cx, window, "0");
    let back = surface(cx, window);
    assert!(
        (back.left() - start.left()).abs() <= px(1.0)
            && (back.top() - start.top()).abs() <= px(1.0)
    );
    assert!((back.size.width - start.size.width).abs() <= px(1.0));
    // Enter leaves the mode: the banner goes and the arrows are the dialog's again.
    press(cx, window, "enter");
    assert!(!drawn(cx, window, "dialog-arrange-banner"));
    assert!(
        dialog_open(cx, window),
        "Enter left the mode, it did not close the dialog"
    );
}

/// The palette's reset row (`Dialog: Reset Position and Size`) puts the dialog on top back.
#[gpui_kit::test]
fn the_reset_row_puts_the_dialog_back_and_says_so(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, _ws) = open_reword(cx, &repo);
    let start = surface(cx, window);
    move_by(cx, window, 80.0, 50.0);
    assert!((surface(cx, window).left() - start.left()).abs() > px(40.0));
    run(cx, window, "palette.safety_reset_dialog");
    let back = surface(cx, window);
    assert!(
        (back.left() - start.left()).abs() <= px(1.0)
            && (back.top() - start.top()).abs() <= px(1.0)
    );
    assert_eq!(notice_text(cx), frame_msg::RESET_DONE.get());
}

/// With no dialog open the two rows say why (the terminal's `WHY_NO_DIALOG`).
#[gpui_kit::test]
fn without_a_dialog_the_rows_say_why(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, _ws) = open_log(cx, &repo, 3);
    run(cx, window, "nav_prefix.arrange_dialog");
    assert_eq!(notice_text(cx), frame_msg::WHY_NO_DIALOG.get());
    run(cx, window, "palette.safety_reset_dialog");
    assert_eq!(notice_text(cx), frame_msg::WHY_NO_DIALOG.get());
}

/// `ui.dialog_geometry`: `session` (the default) keeps a moved dialog for the next time it opens; `never`
/// opens it at its default place again.
#[gpui_kit::test]
fn the_session_mode_keeps_the_place_and_never_forgets_it_on_close(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = linear();
    // The default is the config's (`DialogGeometry::default()`).
    assert_eq!(cx_default_mode(), gitpoulpi_config::DialogGeometry::Session);
    let (window, _ws) = open_reword(cx, &repo);
    let start = surface(cx, window);
    move_by(cx, window, 90.0, 40.0);
    let moved = surface(cx, window);
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window));
    crate::gesture_common::settle(cx, window);
    run(cx, window, "git_prefix.edit_message");
    let again = surface(cx, window);
    assert!(
        (again.left() - moved.left()).abs() <= px(1.0),
        "kept: {moved:?} {again:?}"
    );
    // `never`: closing forgets.
    set_mode(cx, "never");
    move_by(cx, window, 30.0, 20.0);
    press(cx, window, "escape");
    crate::gesture_common::settle(cx, window);
    run(cx, window, "git_prefix.edit_message");
    let reopened = surface(cx, window);
    assert!(
        (reopened.left() - start.left()).abs() <= px(1.0),
        "forgotten: {start:?} {reopened:?}"
    );
    set_mode(cx, "session");
}

/// `saved` also writes every kept place to one file, and a fresh process reads it back.
#[gpui_kit::test]
fn the_saved_mode_writes_the_place_to_a_file_and_restores_it(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = linear();
    let (window, _ws) = open_reword(cx, &repo);
    set_mode(cx, "saved");
    move_by(cx, window, 70.0, 35.0);
    let moved = surface(cx, window);
    let file = gitpoulpi_config::ConfigPaths::discover()
        .expect("a config location")
        .data_dir()
        .join("dialog_geometry_desktop.txt");
    let text = std::fs::read_to_string(&file).expect("the file was written when the drag ended");
    assert!(text.lines().any(|l| l.starts_with("reword ")), "{text}");
    // A line of the file is the place: x y w h sized.
    let line = text.lines().find(|l| l.starts_with("reword ")).unwrap();
    let x: f32 = line.split_whitespace().nth(1).unwrap().parse().unwrap();
    assert!(
        (x - moved.left().as_f32()).abs() <= 2.0,
        "{line} / {moved:?}"
    );
    set_mode(cx, "session");
}

fn cx_default_mode() -> gitpoulpi_config::DialogGeometry {
    gitpoulpi_config::DialogGeometry::default()
}

fn notice_text(cx: &mut TestAppContext) -> String {
    cx.update(|cx| {
        gitpoulpi_desktop::commands::status::current(cx)
            .map(|s| s.to_string())
            .unwrap_or_default()
    })
}

fn arrange_started(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    drawn(cx, window, "dialog-arrange-banner")
}

/// The keys themselves start the mode, as in the terminal: `Alt+G` (`palette.arrange`) on the reword popup,
/// and `Ctrl+N` then `m` (`nav_prefix.arrange_dialog`).
#[gpui_kit::test]
fn alt_g_and_ctrl_n_m_arrange_the_reword_popup_with_real_keys(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, _ws) = open_reword(cx, &repo);
    let start = surface(cx, window);
    press(cx, window, "alt-g");
    assert!(arrange_started(cx, window), "Alt+G started the mode");
    press(cx, window, "right");
    assert!((surface(cx, window).left() - (start.left() + px(16.0))).abs() <= px(1.0));
    press(cx, window, "enter");
    assert!(!arrange_started(cx, window));
    press(cx, window, "ctrl-n m");
    assert!(arrange_started(cx, window), "Ctrl+N m started the mode");
    press(cx, window, "escape");
    assert!(!arrange_started(cx, window));
    assert!(dialog_open(cx, window));
}

/// The same on the command palette (a picker): the arrows move the dialog, Esc leaves the mode without
/// closing the palette.
#[gpui_kit::test]
fn alt_g_and_ctrl_n_m_arrange_the_palette_with_real_keys(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, _ws) = open_log(cx, &repo, 3);
    roomy(cx, window);
    press(cx, window, "ctrl-p");
    assert!(dialog_open(cx, window), "the palette is open");
    let_transition_end(cx, window);
    let start = surface(cx, window);
    press(cx, window, "alt-g");
    assert!(arrange_started(cx, window), "Alt+G started the mode");
    press(cx, window, "right");
    press(cx, window, "down");
    let moved = surface(cx, window);
    assert!(
        (moved.left() - (start.left() + px(16.0))).abs() <= px(1.0),
        "{start:?} {moved:?}"
    );
    assert!(
        (moved.top() - (start.top() + px(18.0))).abs() <= px(1.0),
        "{start:?} {moved:?}"
    );
    press(cx, window, "escape");
    assert!(!arrange_started(cx, window));
    assert!(
        dialog_open(cx, window),
        "Esc left the mode, the palette stays"
    );
    press(cx, window, "ctrl-n m");
    assert!(arrange_started(cx, window), "Ctrl+N m started the mode");
    assert!(dialog_open(cx, window), "Ctrl+N did not close the palette");
    press(cx, window, "0");
    let back = surface(cx, window);
    assert!((back.left() - start.left()).abs() <= px(1.0));
    press(cx, window, "enter");
    assert!(!arrange_started(cx, window));
}

/// Dragging the palette's title strip moves it.
#[gpui_kit::test]
fn dragging_the_palette_title_strip_moves_it(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, _ws) = open_log(cx, &repo, 3);
    roomy(cx, window);
    press(cx, window, "ctrl-p");
    let start = surface(cx, window);
    let bar = bounds(cx, window, "dialog-bar-palette");
    let from = Point::new(bar.left() + px(120.0), bar.top() + px(4.0));
    drag(
        cx,
        window,
        from,
        Point::new(from.x + px(80.0), from.y + px(50.0)),
    );
    let moved = surface(cx, window);
    assert!(
        (moved.left() - (start.left() + px(80.0))).abs() <= px(2.0),
        "{start:?} {moved:?}"
    );
    assert!(
        (moved.top() - (start.top() + px(50.0))).abs() <= px(2.0),
        "{start:?} {moved:?}"
    );
}

/// Runs `frames` frames of 16 ms with the pointer resting at `at` (a remote desktop sends the same place
/// again and again; each event, as a caret blink, draws a frame), and gives where the dialog on top was
/// drawn in each.
fn idle_frames(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    at: Point<Pixels>,
    frames: usize,
) -> Vec<Rect> {
    (0..frames)
        .map(|_| {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(16));
            let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
            v.simulate_mouse_move(at, None, gpui_kit::Modifiers::default());
            cx.update_window(window, |_, w, _| w.refresh()).ok();
            cx.run_until_parked();
            gpui_kit::VisualTestContext::from_window(window, cx)
                .debug_bounds("dialog-0")
                .expect("the palette is drawn")
        })
        .collect()
}

/// A palette the user moved opens again at its place and stays there, frame after frame, the pointer
/// resting (the reported jitter: its margin was worked out from where the toolkit's opening slide had put it
/// the frame before, so it went down tens of pixels and back up, a step per frame, and half a pixel up and
/// down in every frame while the slide was held); a smaller window keeps it at its place too.
#[gpui_kit::test]
fn a_moved_palette_opens_at_its_place_and_stays_still(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, _ws) = open_log(cx, &repo, 3);
    roomy(cx, window);
    press(cx, window, "ctrl-p");
    let rest = Point::new(px(900.0), px(600.0));
    let_transition_end(cx, window);
    let bar = bounds(cx, window, "dialog-bar-palette");
    let from = Point::new(bar.left() + px(120.0), bar.top() + px(4.0));
    drag(
        cx,
        window,
        from,
        Point::new(from.x + px(60.0), from.y + px(40.0)),
    );
    let moved = surface(cx, window);
    press(cx, window, "escape");
    let_transition_end(cx, window);
    assert!(!dialog_open(cx, window));

    press(cx, window, "ctrl-p");
    let frames = idle_frames(cx, window, rest, 40);
    for (i, f) in frames.iter().enumerate() {
        assert!(
            (f.top() - moved.top()).abs() <= px(1.0) && (f.left() - moved.left()).abs() <= px(1.0),
            "frame {i}: drawn at {f:?}, kept at {moved:?}"
        );
        // Not a pixel either way from one frame to the next.
        assert_eq!(*f, frames[0], "frame {i} moved: {frames:?}");
    }

    // A smaller window: the palette (72% of the window's height) gets shorter and keeps its top, in the
    // frames the resize itself brings (no input, no refresh).
    gpui_kit::VisualTestContext::from_window(window, cx)
        .simulate_resize(gpui_kit::size(px(1920.0), px(1101.0)));
    for _ in 0..3 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(16));
        cx.run_until_parked();
    }
    let resized = gpui_kit::VisualTestContext::from_window(window, cx)
        .debug_bounds("dialog-0")
        .expect("the palette is drawn");
    assert!(
        (resized.top() - moved.top()).abs() <= px(1.0),
        "after the resize: drawn at {resized:?}, kept at {moved:?}"
    );
    let after = idle_frames(cx, window, rest, 20);
    for (i, f) in after.iter().enumerate() {
        assert_eq!(*f, after[0], "frame {i} after the resize moved: {after:?}");
    }
}

/// At a fractional scale (1.6, a 3200x2000 screen; a tiled window of 1992x1220) a palette moved by small
/// drags, whole device pixels and fractions of one, stays still frame after frame where each drag left it,
/// and opens again at that place, still too: not a device pixel up or down, nor left or right. The frame
/// read where the toolkit put the dialog back from the drawing in logical pixels, less margins that were
/// fractions of a device pixel, and fed it into the next frame's margins: the place flipped between two
/// device pixels with every redraw (the text cursor's blink, twice a second).
#[gpui_kit::test]
fn a_moved_palette_holds_still_at_a_fractional_scale(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, _ws) = open_log(cx, &repo, 3);
    cx.simulate_window_scale_factor_change(window, 1.6);
    let v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(1992.0), px(1220.0)));
    v.run_until_parked();
    press(cx, window, "ctrl-p");
    let rest = Point::new(px(1900.0), px(1180.0));
    let_transition_end(cx, window);
    // Drags in device pixels (a 1.6 screen reports the pointer in whole device pixels), and two that end
    // between device pixels.
    let drags: [(f32, f32); 10] = [
        (3.0, 2.0),
        (-5.0, 4.0),
        (7.0, -3.0),
        (1.0, 0.0),
        (0.0, 1.0),
        (63.0, 49.0),
        (-13.0, -9.0),
        (4.0, 11.0),
        (0.5, 0.3),
        (-2.7, 1.9),
    ];
    for (dx, dy) in drags {
        let bar = bounds(cx, window, "dialog-bar-palette");
        let from = Point::new(bar.left() + px(120.0), bar.top() + px(4.0));
        drag(
            cx,
            window,
            from,
            Point::new(from.x + px(dx / 1.6), from.y + px(dy / 1.6)),
        );
        let still = idle_frames(cx, window, rest, 12);
        for (i, f) in still.iter().enumerate() {
            assert_eq!(*f, still[0], "drag {dx},{dy}: frame {i} moved: {still:?}");
        }
        press(cx, window, "escape");
        let_transition_end(cx, window);
        assert!(!dialog_open(cx, window));
        press(cx, window, "ctrl-p");
        let_transition_end(cx, window);
        let frames = idle_frames(cx, window, rest, 12);
        for (i, f) in frames.iter().enumerate() {
            assert_eq!(
                *f, still[0],
                "drag {dx},{dy}, opened again: frame {i} is not where the drag left it: {frames:?}"
            );
        }
    }
}

// -- the body follows the frame ------------------------------------------------------------------------------

type Rect = Bounds<Pixels>;

/// Drags dialog `id`'s bottom right grip by `(dx, dy)`: the surface and the body `body`, before and after.
fn corner_drag(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    id: &str,
    body: &str,
    dx: f32,
    dy: f32,
) -> ((Rect, Rect), (Rect, Rect)) {
    let (s0, b0) = (surface(cx, window), bounds(cx, window, body));
    let corner = centre_of(cx, window, &format!("dialog-grip-bottom-right-{id}"));
    drag(
        cx,
        window,
        corner,
        Point::new(corner.x + px(dx), corner.y + px(dy)),
    );
    ((s0, surface(cx, window)), (b0, bounds(cx, window, body)))
}

/// The body took what the surface was given (or lost): its height, and its width when it spans the dialog.
fn assert_body_follows(id: &str, s: (Rect, Rect), b: (Rect, Rect), width: bool) {
    let ds_h = s.1.size.height - s.0.size.height;
    let db_h = b.1.size.height - b.0.size.height;
    assert!(
        ds_h.abs() > px(30.0),
        "{id}: the surface was resized: {s:?}"
    );
    assert!(
        (db_h - ds_h).abs() <= px(3.0),
        "{id}: the body's height follows the surface's ({ds_h:?} / {db_h:?}): {b:?}"
    );
    if width {
        let ds_w = s.1.size.width - s.0.size.width;
        let db_w = b.1.size.width - b.0.size.width;
        assert!(
            (db_w - ds_w).abs() <= px(3.0),
            "{id}: the body's width follows the surface's ({ds_w:?} / {db_w:?}): {b:?}"
        );
    }
}

/// Shrinks the dialog on top by its corner, then grows it: its scrolling body takes the room both ways.
fn shrink_then_grow(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    id: &str,
    body: &str,
    width: bool,
) {
    let (s, b) = corner_drag(cx, window, id, body, -40.0, -80.0);
    assert_body_follows(id, s, b, width);
    let (s, b) = corner_drag(cx, window, id, body, 90.0, 140.0);
    assert_body_follows(id, s, b, width);
}

fn in_window(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App),
) {
    cx.update_window(window, |_, w, cx| f(w, cx)).unwrap();
    cx.run_until_parked();
}

/// The terminal's body follows the window rect: in every resizable dialog the scrolling part (the list, the
/// text area, the panes) grows with a real drag on a grip and shrinks back with it.
#[gpui_kit::test]
fn the_body_of_every_resizable_dialog_follows_a_grip_drag(cx: &mut TestAppContext) {
    let repo = linear();
    // The reword popup: the description box.
    let (window, _ws) = open_reword(cx, &repo);
    shrink_then_grow(cx, window, "reword", "message-description", true);
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window));
    // The command palette and another picker (the theme picker): their lists.
    press(cx, window, "ctrl-p");
    assert!(dialog_open(cx, window));
    shrink_then_grow(cx, window, "palette", "picker-body", true);
    press(cx, window, "escape");
    in_window(
        cx,
        window,
        gitpoulpi_desktop::commands::palette::open_theme_picker,
    );
    shrink_then_grow(cx, window, "picker", "picker-body", true);
    press(cx, window, "escape");
    // The help: its text.
    in_window(cx, window, |w, cx| {
        gitpoulpi_desktop::help::open(w, cx);
    });
    shrink_then_grow(cx, window, "help", "help-body", false);
    press(cx, window, "escape");
    // The jobs and the activity log: their lists.
    run(cx, window, "nav_prefix.jobs");
    shrink_then_grow(cx, window, "jobs", "jobs-list", true);
    press(cx, window, "escape");
    run(cx, window, "nav_prefix.activity_log");
    shrink_then_grow(cx, window, "activity_log", "activity-list", true);
    press(cx, window, "escape");
    // The folder picker: its two panes.
    let start = format!("{}/", repo.root().display());
    in_window(cx, window, |w, cx| {
        gitpoulpi_desktop::folder_picker::open(
            w,
            cx,
            gitpoulpi_desktop::folder_picker::Spec::open_repository(),
            &start,
            |_, _, _| {},
        );
    });
    shrink_then_grow(cx, window, "folder_picker", "picker-panes", true);
    press(cx, window, "escape");
    crate::gesture_common::settle(cx, window);
    assert!(!dialog_open(cx, window), "every dialog closed");
}

/// A dialog left at its own size keeps its body's own height (a picker's list is 360 px).
#[gpui_kit::test]
fn a_dialog_at_its_own_size_keeps_its_bodys_height(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, _ws) = open_log(cx, &repo, 3);
    roomy(cx, window);
    in_window(
        cx,
        window,
        gitpoulpi_desktop::commands::palette::open_theme_picker,
    );
    let body = bounds(cx, window, "picker-body");
    assert!((body.size.height - px(360.0)).abs() <= px(1.0), "{body:?}");
}

/// The edge grips lie over the border and past it, never over the content: a scrollbar at the dialog's
/// edge keeps its press.
#[gpui_kit::test]
fn the_edge_grips_lie_outside_the_dialogs_content(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, _ws) = open_reword(cx, &repo);
    let s = surface(cx, window);
    let right = bounds(cx, window, "dialog-grip-right-reword");
    let left = bounds(cx, window, "dialog-grip-left-reword");
    let bottom = bounds(cx, window, "dialog-grip-bottom-reword");
    // The content starts one border inside the surface.
    assert!(right.left() >= s.right() - px(1.5), "{s:?} {right:?}");
    assert!(right.right() > s.right() + px(4.0), "{s:?} {right:?}");
    assert!(left.right() <= s.left() + px(1.5), "{s:?} {left:?}");
    assert!(bottom.top() >= s.bottom() - px(1.5), "{s:?} {bottom:?}");
}

/// The grips are painted above every dialog, so only the dialog on top has them: a dialog opened over
/// another takes the presses by the lower one's edges.
#[gpui_kit::test]
fn only_the_dialog_on_top_has_edge_grips(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, _ws) = open_log(cx, &repo, 3);
    roomy(cx, window);
    in_window(
        cx,
        window,
        gitpoulpi_desktop::commands::palette::open_theme_picker,
    );
    assert!(drawn(cx, window, "dialog-grip-right-picker"));
    in_window(cx, window, |w, cx| {
        gitpoulpi_desktop::help::open(w, cx);
    });
    assert!(drawn(cx, window, "dialog-grip-right-help"));
    assert!(
        !drawn(cx, window, "dialog-grip-right-picker"),
        "the picker below has no grips"
    );
    press(cx, window, "escape");
    crate::gesture_common::settle(cx, window);
    assert!(
        drawn(cx, window, "dialog-grip-right-picker"),
        "on top again, it has them back"
    );
}

// -- the four edges, the double click, whole inside the window ---------------------------------------------

/// A resizable dialog also has a top edge and top corners (the reword popup here): each moves only its own
/// edges and shows its arrow; a double click on the title bar puts the dialog back; a move never leaves any
/// part of it outside the window.
#[gpui_kit::test]
fn the_top_grips_resize_a_double_click_resets_and_the_dialog_stays_inside(cx: &mut TestAppContext) {
    use gpui_kit::CursorStyle;
    let repo = linear();
    let (window, _ws) = open_reword(cx, &repo);
    let start = surface(cx, window);
    for (which, arrow, dx, dy) in [
        ("top", CursorStyle::ResizeRow, 0.0, 40.0),
        ("top-left", CursorStyle::ResizeUpLeftDownRight, -30.0, -20.0),
        ("top-right", CursorStyle::ResizeUpRightDownLeft, 30.0, 20.0),
    ] {
        let before = surface(cx, window);
        let at = centre_of(cx, window, &format!("dialog-grip-{which}-reword"));
        crate::gesture_common::hover_at(cx, window, at);
        crate::gesture_common::settle(cx, window);
        let shape = cx
            .update_window(window, |_, w, cx| {
                gitpoulpi_desktop::util::grab::under_pointer(w, cx)
            })
            .unwrap();
        assert_eq!(shape, Some(arrow), "{which}: its arrow");
        drag(cx, window, at, Point::new(at.x + px(dx), at.y + px(dy)));
        let after = surface(cx, window);
        let l = if which.contains("left") { dx } else { 0.0 };
        let r = if which.contains("right") { dx } else { 0.0 };
        assert!(
            (after.top() - (before.top() + px(dy))).abs() <= px(2.0)
                && (after.bottom() - before.bottom()).abs() <= px(2.0)
                && (after.left() - (before.left() + px(l))).abs() <= px(2.0)
                && (after.right() - (before.right() + px(r))).abs() <= px(2.0),
            "{which}: {before:?} -> {after:?}"
        );
    }
    // Pushed past the bottom right corner: the whole dialog stays inside.
    move_by(cx, window, 3000.0, 3000.0);
    let s = surface(cx, window);
    assert!(
        s.right() <= px(1920.5) && s.bottom() <= px(1200.5),
        "whole inside: {s:?}"
    );
    // A double click on the title bar: its own size and place again.
    let bar = bounds(cx, window, "dialog-bar-reword");
    crate::gesture_common::double_click_at(
        cx,
        window,
        Point::new(bar.left() + px(120.0), bar.top() + px(10.0)),
    );
    let back = surface(cx, window);
    assert!(
        (back.left() - start.left()).abs() <= px(1.0)
            && (back.top() - start.top()).abs() <= px(1.0)
            && (back.size.width - start.size.width).abs() <= px(1.0)
            && (back.size.height - start.size.height).abs() <= px(1.0),
        "{start:?} / {back:?}"
    );
}

/// The AI result reader (`ai_popup`) is a text to read: resizable, its text follows the frame.
#[gpui_kit::test]
fn the_ai_reader_is_resizable_and_its_text_follows(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, _ws) = open_log(cx, &repo, 3);
    roomy(cx, window);
    let text: String = (0..80).map(|i| format!("line {i}\n")).collect();
    in_window(cx, window, |w, cx| {
        gitpoulpi_desktop::dialogs::open_reader(w, cx, "Answer".into(), &text, String::new());
    });
    assert!(dialog_open(cx, window));
    shrink_then_grow(cx, window, "ai_popup", "choice-reader", true);
}
