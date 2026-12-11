//! The toolbar against the terminal UI, driven by real clicks on the headless window: the Undo arrow opens the
//! undo history, a dimmed button still says why it cannot run, the buttons that do not fit in a narrow window
//! go behind a `...` menu (nothing vanishes), and the toolbar follows `ui.toolbar_position` and
//! `ui.toolbar_align`.

use crate::tabs_common::*;

use gitpoulpi_i18n::msg;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    Pixels, Point, TestAppContext, VisualTestContext,
};

fn sim<E: gpui_kit::InputEvent>(cx: &mut TestAppContext, window: AnyWindowHandle, event: E) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_event(event);
    v.run_until_parked();
}

fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn bounds(cx: &mut TestAppContext, window: AnyWindowHandle, id: &str) -> Option<Bounds<Pixels>> {
    let id: &'static str = Box::leak(id.to_string().into_boxed_str());
    VisualTestContext::from_window(window, cx).debug_bounds(id)
}

fn click_at(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    sim(
        cx,
        window,
        MouseDownEvent {
            position: at,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: 1,
            first_mouse: false,
        },
    );
    sim(
        cx,
        window,
        MouseUpEvent {
            position: at,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: 1,
        },
    );
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, id: &str) {
    draw(cx, window);
    let at = bounds(cx, window, id)
        .unwrap_or_else(|| panic!("{id} is drawn"))
        .center();
    click_at(cx, window, at);
}

fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32, h: f32) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(w), gpui_kit::px(h)));
    v.run_until_parked();
    draw(cx, window);
}

const ALL: [&str; 9] = [
    "tb-undo",
    "tb-redo",
    "tb-pull",
    "tb-push",
    "tb-branch",
    "tb-tag",
    "tb-stash",
    "tb-pop",
    "tb-search",
];

#[gpui_kit::test]
fn the_undo_arrow_opens_the_undo_history_like_the_terminal_uis_arrow(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    resize(cx, w.window, 1920.0, 1200.0);
    assert!(cx
        .update(|cx| gitpoulpi_desktop::panels::activity::open_safety_tab(cx))
        .is_none());
    click(cx, w.window, "tb-undo-arrow");
    draw(cx, w.window);
    let tab = cx.update(|cx| gitpoulpi_desktop::panels::activity::open_safety_tab(cx));
    assert_eq!(
        format!("{tab:?}"),
        "Some(History)",
        "the arrow opens the History tab of the undo panel, not a menu"
    );
    // The desktop's undo history is a dialog of its own size (the owner's call; `safety_size_window.rs`),
    // its title "Undo history" on top, its key line at the bottom.
    let panel = bounds(cx, w.window, "safety-panel").expect("the panel is drawn");
    assert!(
        panel.size.width.as_f32() <= 800.0,
        "the panel fits its rows, not the window: {panel:?}"
    );
    let title = bounds(cx, w.window, "safety-title").expect("the title is drawn");
    let hints = bounds(cx, w.window, "safety-hints").expect("the key line is drawn");
    assert!(title.top() < hints.top() && hints.bottom() <= panel.bottom() + gpui_kit::px(1.0));
    assert!(
        panel.bottom() - hints.bottom() < gpui_kit::px(16.0),
        "the key line sits at the bottom: {hints:?} in {panel:?}"
    );
    let (title_text, line) = cx.update(|cx| {
        let v = gitpoulpi_desktop::panels::activity::open_safety_view(cx).expect("open");
        let v = v.read(cx);
        (v.title(), v.hint_line())
    });
    assert_eq!(title_text, msg::undo_safety::TITLE_HISTORY.get());
    assert_eq!(
        line,
        "\u{2191}\u{2193} move \u{00b7} 1-3 view \u{00b7} u undo up to here \u{00b7} r restore \u{00b7} y redo up to here \u{00b7} . menu"
    );
}

#[gpui_kit::test]
fn a_dimmed_button_still_answers_with_the_reason(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    resize(cx, w.window, 1920.0, 1200.0);
    // Nothing was done in this session: Redo has nothing to redo and Pop has no stash.
    click(cx, w.window, "tb-redo");
    let said = notice(cx);
    assert_eq!(said, msg::undo_ui::NOTHING_TO_REDO.get(), "Redo says why");
    click(cx, w.window, "tb-pop");
    let said = notice(cx);
    assert!(!said.is_empty(), "Pop with no stash says so: {said:?}");
}

#[gpui_kit::test]
fn what_does_not_fit_goes_behind_a_more_menu_and_nothing_vanishes(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    resize(cx, w.window, 1920.0, 1200.0);
    for id in ALL {
        assert!(
            bounds(cx, w.window, id).is_some(),
            "{id} is on the wide bar"
        );
    }
    assert!(
        bounds(cx, w.window, "tb-more").is_none(),
        "no `...` when all fit"
    );

    resize(cx, w.window, 640.0, 700.0);
    let toolbar = bounds(cx, w.window, "toolbar").expect("the toolbar");
    let more = bounds(cx, w.window, "tb-more").expect("a `...` when the buttons do not fit");
    assert!(more.right() <= toolbar.right() + gpui_kit::px(1.0));
    // The least important go first (Search, Tag); Pull and Push are kept the longest.
    assert!(bounds(cx, w.window, "tb-pull").is_some());
    assert!(bounds(cx, w.window, "tb-push").is_some());
    assert!(
        bounds(cx, w.window, "tb-search").is_none(),
        "Search goes first"
    );
    for id in ALL {
        if let Some(b) = bounds(cx, w.window, id) {
            assert!(
                b.right() <= toolbar.right() + gpui_kit::px(1.0),
                "{id} stays inside the bar"
            );
        }
    }
    // Every hidden button is a row of the menu, and a row runs what its button runs: Search opens the
    // Log's find bar.
    click(cx, w.window, "tb-more");
    draw(cx, w.window);
    let ws = w.ws(cx, 0);
    assert!(!ws.read_with(cx, |ws, cx| ws.log.read(cx).search_is_open()));
    // Search is the last button of the bar, so its row is the last of the menu.
    let mut last = 0;
    while bounds(cx, w.window, &format!("ref-menu-row-{}", last + 1)).is_some() {
        last += 1;
    }
    assert!(last >= 1, "the menu lists the hidden buttons");
    let at = bounds(cx, w.window, &format!("ref-menu-row-{last}"))
        .unwrap()
        .center();
    click_at(cx, w.window, at);
    draw(cx, w.window);
    assert!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).search_is_open()),
        "the hidden Search button's row opened the find bar"
    );
    // Back to wide: the bar is whole again.
    resize(cx, w.window, 1920.0, 1200.0);
    for id in ALL {
        assert!(bounds(cx, w.window, id).is_some(), "{id} is back");
    }
}

fn with_toolbar_setting(cx: &mut TestAppContext, line: &str) -> Win {
    let repo = repo_with(2);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("desktop.toml"), format!("[ui]\n{line}\n")).unwrap();
    let w = open_on_in(cx, repo.root(), dir).keeping(repo);
    resize(cx, w.window, 1600.0, 900.0);
    w
}

#[gpui_kit::test]
fn the_toolbar_follows_its_position_and_alignment_settings(cx: &mut TestAppContext) {
    // Bottom and start: the defaults (`ui.toolbar_position`, `ui.toolbar_align`).
    let w = with_toolbar_setting(cx, "");
    let bar = bounds(cx, w.window, "toolbar").unwrap();
    let undo = bounds(cx, w.window, "tb-undo").unwrap();
    assert!(
        bar.origin.y > gpui_kit::px(600.0),
        "the toolbar is under the panes"
    );
    assert!(
        undo.origin.x - bar.origin.x < gpui_kit::px(40.0),
        "packed at the start"
    );

    let w = with_toolbar_setting(cx, "toolbar_position = \"top\"");
    let bar = bounds(cx, w.window, "toolbar").unwrap();
    assert!(
        bar.origin.y < gpui_kit::px(200.0),
        "the toolbar is above the panes"
    );

    let w = with_toolbar_setting(cx, "toolbar_align = \"end\"");
    let bar = bounds(cx, w.window, "toolbar").unwrap();
    let search = bounds(cx, w.window, "tb-search").unwrap();
    assert!(
        bar.right() - search.right() < gpui_kit::px(40.0),
        "packed at the end"
    );

    let w = with_toolbar_setting(cx, "toolbar_align = \"center\"");
    let bar = bounds(cx, w.window, "toolbar").unwrap();
    let undo = bounds(cx, w.window, "tb-undo").unwrap();
    let search = bounds(cx, w.window, "tb-search").unwrap();
    let left = undo.origin.x - bar.origin.x;
    let right = bar.right() - search.right();
    assert!((left - right).abs() < gpui_kit::px(40.0), "centered");

    // A column beside the panes: the buttons stack.
    let w = with_toolbar_setting(cx, "toolbar_position = \"left\"");
    let bar = bounds(cx, w.window, "toolbar").unwrap();
    let undo = bounds(cx, w.window, "tb-undo").unwrap();
    let pull = bounds(cx, w.window, "tb-pull").unwrap();
    assert!(bar.size.width < gpui_kit::px(260.0) && bar.size.height > gpui_kit::px(400.0));
    assert!(pull.origin.y > undo.origin.y, "one button under the other");
    assert!(
        (pull.origin.x - undo.origin.x).abs() < gpui_kit::px(2.0),
        "in one column"
    );
}

#[gpui_kit::test]
fn the_status_line_keeps_activity_at_the_right_end_at_any_width(cx: &mut TestAppContext) {
    use gpui_kit::component::WindowExt as _;
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    for width in [1920.0_f32, 900.0, 640.0] {
        resize(cx, w.window, width, 700.0);
        let activity = bounds(cx, w.window, "status-activity").expect("Activity is drawn");
        assert!(
            activity.right() <= gpui_kit::px(width) + gpui_kit::px(1.0),
            "Activity is inside the window at {width}"
        );
        assert!(
            gpui_kit::px(width) - activity.right() < gpui_kit::px(40.0),
            "Activity sits at the right end at {width}"
        );
    }
    // A click on it opens the Activity Log.
    click(cx, w.window, "status-activity");
    let open = cx
        .update_window(w.window, |_, win, cx| win.has_active_dialog(cx))
        .unwrap();
    assert!(open, "the Activity Log is open");
}

/// The terminal UI's `toolbar_priority`: 0 is kept longest.
const PRIORITY: [(&str, u8); 9] = [
    ("tb-pull", 0),
    ("tb-push", 1),
    ("tb-branch", 2),
    ("tb-undo", 3),
    ("tb-redo", 4),
    ("tb-stash", 5),
    ("tb-pop", 6),
    ("tb-search", 7),
    ("tb-tag", 8),
];

/// The width a button really takes on the bar (its split arrow included): measured on the wide bar.
fn real_width(cx: &mut TestAppContext, window: AnyWindowHandle, id: &str) -> f32 {
    let b = bounds(cx, window, id).unwrap_or_else(|| panic!("{id} is on the wide bar"));
    let arrow = match id {
        "tb-undo" => bounds(cx, window, "tb-undo-arrow"),
        "tb-pull" => bounds(cx, window, "tb-pull-arrow"),
        "tb-push" => bounds(cx, window, "tb-push-arrow"),
        _ => None,
    };
    match arrow {
        Some(a) => (a.right() - b.left()).as_f32(),
        None => b.size.width.as_f32(),
    }
}

/// Which buttons give way is decided from the widths the buttons really have, not from estimates: at every
/// width the bar keeps the most important buttons that really fit (no more, no fewer), hides the rest in the
/// `...` menu in the terminal UI's order (the least important first), and nothing leaves the bar.
#[gpui_kit::test]
fn the_buttons_that_give_way_are_chosen_from_their_real_widths(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    resize(cx, w.window, 1920.0, 1200.0);
    let real: Vec<(&str, u8, f32)> = PRIORITY
        .iter()
        .map(|(id, p)| (*id, *p, real_width(cx, w.window, id)))
        .collect();
    let gap = 6.0_f32;
    let mut saw_hidden = std::collections::BTreeSet::new();
    let mut width = 1500.0;
    while width >= 300.0 {
        resize(cx, w.window, width, 700.0);
        let toolbar = bounds(cx, w.window, "toolbar").expect("the toolbar");
        let more = bounds(cx, w.window, "tb-more");
        let shown: Vec<&(&str, u8, f32)> = real
            .iter()
            .filter(|(id, _, _)| bounds(cx, w.window, id).is_some())
            .collect();
        let hidden: Vec<&(&str, u8, f32)> = real
            .iter()
            .filter(|(id, _, _)| bounds(cx, w.window, id).is_none())
            .collect();
        // Nothing leaves the bar, `...` included.
        for (id, _, _) in &shown {
            let b = bounds(cx, w.window, id).unwrap();
            assert!(
                b.right() <= toolbar.right() + gpui_kit::px(1.0),
                "{id} at {width}"
            );
        }
        assert_eq!(
            more.is_some(),
            !hidden.is_empty(),
            "`...` iff something is hidden ({width})"
        );
        if let Some(m) = more {
            assert!(
                m.right() <= toolbar.right() + gpui_kit::px(1.0),
                "`...` at {width}"
            );
        }
        // The least important give way first: no hidden button is more important than a shown one.
        let worst_shown = shown.iter().map(|(_, p, _)| *p).max().unwrap_or(0);
        let best_hidden = hidden.iter().map(|(_, p, _)| *p).min().unwrap_or(u8::MAX);
        assert!(
            best_hidden > worst_shown,
            "{width}: hidden {hidden:?} shown {shown:?}"
        );
        // And only as many as had to: bringing the most important hidden button back would not fit.
        if let (Some(m), Some(back)) = (more, hidden.iter().min_by_key(|(_, p, _)| *p)) {
            let used = (m.right() - toolbar.left()).as_f32();
            let with_back = used + gap + back.2;
            let room = toolbar.size.width.as_f32() - 16.0;
            assert!(
                with_back > room - 1.0,
                "{width}: {} would still have fitted ({with_back} <= {room})",
                back.0
            );
        }
        for (id, _, _) in &hidden {
            saw_hidden.insert(*id);
        }
        width -= 20.0;
    }
    // Over the sweep the order they went in is the terminal UI's: Tag and Search first, Pull and Push last.
    assert!(saw_hidden.contains("tb-tag") && saw_hidden.contains("tb-search"));
    assert!(!saw_hidden.contains("tb-pull"));
}
