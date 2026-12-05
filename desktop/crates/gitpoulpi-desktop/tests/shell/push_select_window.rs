//! "Push to selected remotes..." from a branch's menu, the terminal UI's selection step: the branch's
//! upstream starts ticked, "Remember for this branch" writes the ticked remotes as its push targets,
//! the button is Next, and Esc closes the form.

use crate::refs_ops_common;

use gitpoulpi_i18n::msg;
use gpui_kit::{AppContext as _, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext};
use refs_ops_common::*;

/// Right-clicks `main` in the Refs pane and clicks its "Push to selected remotes..." row, then waits
/// for the form.
fn open_select(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) {
    let p = row_point(cx, window, ws, local("main"));
    let at = gpui_kit::Point::new(p.x + gpui_kit::px(60.0), p.y);
    sim(
        cx,
        window,
        MouseDownEvent {
            position: at,
            modifiers: Default::default(),
            button: MouseButton::Right,
            click_count: 1,
            first_mouse: false,
        },
    );
    sim(
        cx,
        window,
        MouseUpEvent {
            position: at,
            modifiers: Default::default(),
            button: MouseButton::Right,
            click_count: 1,
        },
    );
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("a right click opens the menu");
    let labels = menu.read_with(cx, |m, _| m.labels());
    let ix = labels
        .iter()
        .position(|l| l.contains(msg::remotes::PUSH_TO_SELECTED.get()))
        .unwrap_or_else(|| panic!("no push-to-selected row in {labels:?}"));
    frames(cx, window, 3);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    let sel: &'static str = Box::leak(format!("ref-menu-row-{ix}").into_boxed_str());
    let row = v.debug_bounds(sel).expect("the row was drawn").center();
    v.simulate_click(row, Default::default());
    v.run_until_parked();
    wait_until(cx, "the selection form", |cx| {
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some()
    });
    draw_frames(cx, window);
}

fn dialog_up(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle) -> bool {
    cx.update_window(window, |_, w, cx| {
        use gpui_kit::component::WindowExt as _;
        w.has_active_dialog(cx)
    })
    .unwrap()
}

#[gpui_kit::test]
fn push_to_selected_ticks_the_upstream_offers_remember_and_esc_closes(cx: &mut TestAppContext) {
    let repo = repo();
    let mirror = tempfile::tempdir().unwrap();
    repo.git(&["init", "--bare", "-q", mirror.path().to_str().unwrap()]);
    repo.git(&["remote", "add", "mirror", mirror.path().to_str().unwrap()]);
    let (window, ws) = open(cx, &repo);

    open_select(cx, window, &ws);
    let f = form(cx);
    let (labels, buttons, hints) = f.read_with(cx, |f, _| {
        let labels: Vec<String> = f
            .spec()
            .fields
            .iter()
            .map(|field| match field {
                gitpoulpi_desktop::form_dialog::Field::Check { label, .. } => label.clone(),
                _ => String::new(),
            })
            .collect();
        (labels, f.spec().submit.clone(), f.hint_line())
    });
    let at = |name: &str| {
        labels
            .iter()
            .position(|l| l == name)
            .unwrap_or_else(|| panic!("{name} in {labels:?}"))
    };
    let (mirror_ix, origin_ix, remember_ix) = (
        at("mirror"),
        at("origin"),
        at(msg::push_group::REMEMBER.get()),
    );
    assert_eq!(labels.len(), 3, "mirror, origin and Remember: {labels:?}");
    assert_eq!(
        buttons,
        msg::push_group::BTN_NEXT.get(),
        "the button is Next"
    );
    assert!(hints.contains("Space"), "a key line: {hints}");
    let values = f.read_with(cx, |f, cx| f.values(cx));
    assert!(!values.check(mirror_ix), "mirror is not configured");
    assert!(values.check(origin_ix), "origin is main's upstream: ticked");
    assert!(!values.check(remember_ix), "Remember starts off");

    press(cx, window, "escape");
    assert!(!dialog_up(cx, window), "Esc closes the form");

    // Tick mirror and Remember, Next: mirror becomes main's push target.
    open_select(cx, window, &ws);
    let f = form(cx);
    f.update(cx, |f, cx| {
        f.set_check(mirror_ix, true, cx);
        f.set_check(remember_ix, true, cx);
    });
    submit(cx, window);
    wait_until(cx, "mirror remembered", |_| {
        repo.try_git(&["config", "--get-all", "branch.main.gitpoulpi-push-to"])
            .is_some_and(|v| v.contains("mirror"))
    });
}
