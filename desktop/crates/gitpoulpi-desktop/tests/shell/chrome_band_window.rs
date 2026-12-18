//! The chrome's bands against the terminal UI (`chrome::split`): the status line is the first row, above the
//! tab bar, when `ui.statusbar_position = top` (the last row otherwise), and the "Open in" popup hangs under
//! its button, not at the pointer. Real clicks on the headless window.

use crate::gesture_common::{bounds, click_at, drawn, settle, wide_for};
use crate::tabs_common::*;

use gpui_kit::{AnyWindowHandle, AppContext as _, Modifiers, TestAppContext, VisualTestContext};

fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32, h: f32) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(w), gpui_kit::px(h)));
    v.run_until_parked();
    settle(cx, window);
}

fn with_ui(cx: &mut TestAppContext, line: &str) -> Win {
    let repo = repo_with(2);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("desktop.toml"), format!("[ui]\n{line}\n")).unwrap();
    // Room for the whole path and "Open in", however long the temp folder makes the fixture's path.
    let width = wide_for(repo.root(), 1600.0);
    let w = open_on_in(cx, repo.root(), dir).keeping(repo);
    resize(cx, w.window, width, 900.0);
    w
}

#[gpui_kit::test]
fn the_status_line_is_the_last_row_by_default_and_the_first_above_the_tabs_when_on_top(
    cx: &mut TestAppContext,
) {
    // `ui.statusbar_position` defaults to the bottom (gitpoulpi-config schema/ui.rs, `StatusbarPosition`).
    let w = with_ui(cx, "");
    let status = bounds(cx, w.window, "status-activity");
    let tab = bounds(cx, w.window, "tab-0");
    assert!(status.origin.y > tab.origin.y, "under the tabs by default");
    assert!(status.origin.y > gpui_kit::px(800.0), "the last row");

    let w = with_ui(cx, "statusbar_position = \"top\"");
    let status = bounds(cx, w.window, "status-activity");
    let tab = bounds(cx, w.window, "tab-0");
    assert!(
        status.bottom() <= tab.origin.y,
        "the status line is above the tab bar: {status:?} {tab:?}"
    );
    assert!(
        status.origin.y < gpui_kit::px(120.0),
        "the first row under the title bar"
    );
    let toolbar = bounds(cx, w.window, "toolbar");
    assert!(
        toolbar.origin.y > gpui_kit::px(800.0),
        "the toolbar keeps its place under the panes"
    );
}

#[gpui_kit::test]
fn each_side_pane_has_a_collapse_button_and_leaves_a_restore_strip(cx: &mut TestAppContext) {
    let w = with_ui(cx, "");
    for (button, strip) in [
        ("refs-collapse", "refs-strip"),
        ("status-collapse", "status-strip"),
    ] {
        assert!(drawn(cx, w.window, button), "{button} is in its pane");
        assert!(!drawn(cx, w.window, strip), "no strip while the pane shows");
        let at = crate::gesture_common::centre(cx, w.window, button);
        click_at(cx, w.window, at, Modifiers::default());
        assert!(drawn(cx, w.window, strip), "{strip} stands for the pane");
        assert!(!drawn(cx, w.window, button), "the pane is gone");
        let at = crate::gesture_common::centre(cx, w.window, strip);
        click_at(cx, w.window, at, Modifiers::default());
        assert!(
            drawn(cx, w.window, button),
            "the strip brought the pane back"
        );
    }
    // Refs: the button sits at the pane's right end; Status: at its left end (the terminal UI's corners).
    let refs = bounds(cx, w.window, "refs-collapse");
    let status = bounds(cx, w.window, "status-collapse");
    assert!(refs.origin.x < status.origin.x, "Refs left, Status right");
    assert!(refs.origin.y < gpui_kit::px(200.0) && status.origin.y < gpui_kit::px(200.0));
}

#[gpui_kit::test]
fn the_open_in_popup_hangs_under_its_button_not_at_the_pointer(cx: &mut TestAppContext) {
    let w = with_ui(cx, "");
    let button = bounds(cx, w.window, "title-open-in");
    // Click the button's right end: a popup placed at the pointer would start there.
    let at = gpui_kit::Point::new(button.right() - gpui_kit::px(4.0), button.center().y);
    click_at(cx, w.window, at, Modifiers::default());
    assert!(drawn(cx, w.window, "open-in-list"), "the popup is open");
    let popup = bounds(cx, w.window, "open-in-list");
    assert!(
        (popup.origin.x - button.origin.x).abs() < gpui_kit::px(2.0),
        "left edges aligned: popup {popup:?}, button {button:?}"
    );
    assert!(
        (popup.origin.y - button.bottom()).abs() < gpui_kit::px(4.0),
        "directly under the button: popup {popup:?}, button {button:?}"
    );
}

/// The Status pane's collapse chevron stands at the start of the pane's first title row, centred on the pane's first title
/// row (the working changes' header): it covers nothing of that row and sits on its line, as the Refs
/// pane's chevron sits on its title's line (the terminal UI's `>` before the pane's title, on one row).
#[gpui_kit::test]
fn the_status_pane_chevron_sits_on_the_first_title_row_and_covers_none_of_it(
    cx: &mut TestAppContext,
) {
    let repo = repo_with(2);
    std::fs::write(repo.root().join("dirty.txt"), "x\n").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let w = open_on_in(cx, repo.root(), dir).keeping(repo);
    resize(cx, w.window, 1600.0, 900.0);
    let chevron = bounds(cx, w.window, "status-collapse");
    let discard = bounds(cx, w.window, "discard-all");
    let title = bounds(cx, w.window, "wip-title");
    let near = gpui_kit::px(2.0);
    assert!(
        (chevron.center().y - title.center().y).abs() <= near,
        "on the title's line: chevron {chevron:?}, title {title:?}"
    );
    assert!(
        chevron.right() <= discard.left(),
        "left of the row's first button, not over it: chevron {chevron:?}, button {discard:?}"
    );
    let pane = bounds(cx, w.window, "pane-right");
    assert!(
        chevron.left() >= pane.left(),
        "inside the pane: {chevron:?} {pane:?}"
    );
}

/// The Status pane's `›` mirrors the Refs pane's `‹` in every view the pane shows (the working changes, a
/// commit's details, a comparison): the same square, the same inset from the pane's outer edge, centred on the
/// pane's first title row, left of the title. Inside the pane's frame (the first box's left border line when
/// the view is boxed, else the pane's edge) by the Refs chevron's gap to its pane's edge: never on a border
/// line, outside it, or in the gap between the panes (the owner's screenshot had it against the divider,
/// left of the details box's border).
#[gpui_kit::test]
fn the_status_pane_chevron_mirrors_the_refs_chevron_in_every_view(cx: &mut TestAppContext) {
    let repo = repo_with(3);
    std::fs::write(repo.root().join("dirty.txt"), "x\n").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let w = open_on_in(cx, repo.root(), dir).keeping(repo);
    resize(cx, w.window, 1600.0, 900.0);
    let window = w.window;
    let refs_pane = bounds(cx, window, "pane-refs");
    let refs = bounds(cx, window, "refs-collapse");
    let refs_row = bounds(cx, window, "refs-header");
    let refs_inset = refs_pane.right() - refs.right();
    assert!(
        (refs.center().y - refs_row.center().y).abs() <= gpui_kit::px(1.0),
        "Refs: on its title row {refs:?} {refs_row:?}"
    );
    let ctrl = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    // Row 0 is the working changes (a dirty tree), row 1 a commit; row 1 then Ctrl+row 2 compares them.
    // Each view with a selector only it draws.
    type Clicks<'a> = &'a [(&'a str, Modifiers)];
    let views: [(&str, &str, Clicks); 3] = [
        (
            "working changes",
            "discard-all",
            &[("log-row-0", Modifiers::default())],
        ),
        (
            "commit details",
            "detail-commit",
            &[("log-row-1", Modifiers::default())],
        ),
        (
            "comparison",
            "compare-header",
            &[("log-row-1", Modifiers::default()), ("log-row-2", ctrl)],
        ),
    ];
    for (view, only, clicks) in views {
        for (row, m) in clicks {
            let at = crate::gesture_common::centre(cx, window, row);
            click_at(cx, window, at, *m);
        }
        settle(cx, window);
        assert!(drawn(cx, window, only), "{view} is shown");
        let pane = bounds(cx, window, "pane-right");
        let chevron = bounds(cx, window, "status-collapse");
        let title = bounds(cx, window, "right-first-title");
        let near = gpui_kit::px(1.0);
        // The pane's frame line on the chevron's side: the first box's left border line when the view is
        // boxed (a commit's details, a comparison), else the divider, the pane's first column (the Refs
        // pane's divider is the column after it).
        let divider = pane.left() + gpui_kit::px(gitpoulpi_desktop::panels::right::DIVIDER_W);
        let frame = crate::gesture_common::border_lines(cx, window)
            .into_iter()
            .map(|l| l.bounds)
            .filter(|l| {
                l.size.width <= gpui_kit::px(2.0)
                    && l.left() >= pane.left()
                    && l.right() <= chevron.center().x
                    && l.top() <= chevron.top()
                    && l.bottom() >= chevron.bottom()
            })
            .map(|l| l.right())
            .fold(divider, |a, b| if b > a { b } else { a });
        // The square's gap to the line is the Refs square's, the `›` moved by the glyph's skew so the two
        // inks stand as far from their lines (measured on Windows).
        let skew = gpui_kit::px(gitpoulpi_desktop::panels::right::CHEVRON_GLYPH_SKEW);
        let gap = chevron.left() - frame;
        assert!(
            (gap - refs_inset - skew).abs() <= gpui_kit::px(0.5),
            "{view}: inside its frame line at {frame:?} by the Refs chevron's gap to its pane's edge \
             ({refs_inset:?}) and the glyph skew, not {gap:?}: {chevron:?} in {pane:?}"
        );
        assert!(
            (chevron.size.width - refs.size.width).abs() <= near
                && (chevron.size.height - refs.size.height).abs() <= near,
            "{view}: the same square: {chevron:?} {refs:?}"
        );
        assert!(
            (chevron.center().y - title.center().y).abs() <= near,
            "{view}: centred on the first title row: {chevron:?} {title:?}"
        );
        // In the title row's lead (the row leaves it the room; `..._covers_none_of_it` checks the text).
        assert!(
            chevron.left() >= title.left() - near && chevron.right() <= title.right(),
            "{view}: in the first title row: {chevron:?} {title:?}"
        );
    }
}

/// The pointer over a tab is the pointing hand (a click shows the tab), never the open hand; the closed hand
/// only while the tab is really carried. Global search and the gear show the pointing hand of every button.
#[gpui_kit::test]
fn a_tab_and_the_title_buttons_show_the_pointing_hand_and_a_carried_tab_the_closed_hand(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_desktop::util::grab;
    let (a, b) = (repo_with(1), repo_with(1));
    let w = open_on(cx, a.root()).keeping(a);
    w.open_path(cx, b.root());
    wait_until(cx, "two tabs", |cx| {
        w.shell.read_with(cx, |s, _| s.tab_count()) == 2
    });
    let w = w.keeping(b);
    resize(cx, w.window, 1600.0, 900.0);
    let window = w.window;
    let probe = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, win, cx| {
            (grab::pointing(win, cx), grab::shown(win, cx))
        })
        .unwrap()
    };
    let hover = |cx: &mut TestAppContext, at: gpui_kit::Point<gpui_kit::Pixels>| {
        let mut v = VisualTestContext::from_window(window, cx);
        v.simulate_mouse_move(at, None, Modifiers::default());
        v.run_until_parked();
        settle(cx, window);
    };
    for sel in ["tab-0", "global-search", "gear"] {
        let at = bounds(cx, window, sel).center();
        hover(cx, at);
        assert_eq!(
            probe(cx),
            (true, None),
            "{sel}: the pointing hand, no open hand"
        );
    }
    // Carried toward the other tab, the button still down: the closed hand.
    let from = bounds(cx, window, "tab-0").center();
    let to = bounds(cx, window, "tab-1").center();
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_down(from, gpui_kit::MouseButton::Left, Modifiers::default());
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        let p = gpui_kit::Point::new(from.x + (to.x - from.x) * t, from.y);
        v.simulate_mouse_move(p, gpui_kit::MouseButton::Left, Modifiers::default());
        v.run_until_parked();
    }
    settle(cx, window);
    assert!(
        cx.update(|cx| cx.has_active_drag()),
        "the tab is really carried"
    );
    assert_eq!(probe(cx).1, Some(grab::HELD), "carried: the closed hand");
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_up(to, gpui_kit::MouseButton::Left, Modifiers::default());
    v.run_until_parked();
    settle(cx, window);
    assert_ne!(probe(cx).1, Some(grab::HELD), "let go: no closed hand");
}

/// Every control of the title bar covers the window's drag area under it: on Windows the system shows its
/// own arrow over the drag area (the caption) and takes a press there for a window move, so Global search,
/// the gear, the octopus and the version chip showed the arrow, unlike every other button. Between them,
/// the bar is still the drag area.
#[gpui_kit::test]
fn the_title_bar_controls_cover_the_drag_area_so_they_keep_their_hand(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::util::grab;
    let a = repo_with(1);
    let w = open_on(cx, a.root()).keeping(a);
    resize(cx, w.window, 1600.0, 900.0);
    let window = w.window;
    let caption = |cx: &mut TestAppContext, at: gpui_kit::Point<gpui_kit::Pixels>| {
        let mut v = VisualTestContext::from_window(window, cx);
        v.simulate_mouse_move(at, None, Modifiers::default());
        v.run_until_parked();
        settle(cx, window);
        cx.update_window(window, |_, win, _| grab::caption_under_pointer(win))
            .unwrap()
    };
    for sel in ["global-search", "gear", "title-about", "title-version"] {
        let at = bounds(cx, window, sel).center();
        assert!(
            !caption(cx, at),
            "{sel} leaves the drag area under the pointer"
        );
    }
    // The bar between the name and the right end is still the drag area.
    let name = bounds(cx, window, "title-name");
    let at = gpui_kit::point(name.center().x, name.center().y);
    assert!(caption(cx, at), "the plain bar is the drag area");
}
