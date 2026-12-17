//! "Push to selected remotes..." from a branch's menu, the terminal UI's two steps: the selection (the
//! branch's upstream starts ticked with the branch's name beside each remote, "Remember for this branch"
//! writes the ticked remotes as its push targets, Next before Cancel, Esc closes), then Enter shows the plan
//! (Remote / State / Action, the tags box, "Then: ...", Fetch again / Skip problems / Cancel / Run) and
//! Ctrl+Enter runs it.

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

/// The selection step's table, the open form's body.
fn select_table(
    cx: &mut TestAppContext,
) -> gpui_kit::Entity<gitpoulpi_desktop::push_plan::SelectTable> {
    let f = form(cx);
    let view = f
        .read_with(cx, |f, _| f.body_view())
        .expect("the selection step has its table");
    view.downcast::<gitpoulpi_desktop::push_plan::SelectTable>()
        .unwrap_or_else(|_| panic!("the body is the selection table"))
}

#[gpui_kit::test]
fn push_to_selected_ticks_the_upstream_offers_remember_and_esc_closes(cx: &mut TestAppContext) {
    let repo = repo();
    let mirror = tempfile::tempdir().unwrap();
    repo.git(&["init", "--bare", "-q", mirror.path().to_str().unwrap()]);
    repo.git(&["remote", "add", "mirror", mirror.path().to_str().unwrap()]);
    let (window, ws) = open(cx, &repo);

    open_select(cx, window, &ws);
    // Centred in the window, as the terminal UI's push group dialog (`dialog_kit::centered`). The test
    // window's dialogs all snap to its edge margin, so the frame is asked, not the pixels.
    assert!(
        form(cx).read_with(cx, |f, _| f.centered()),
        "a centred dialog"
    );
    let f = form(cx);
    let (buttons, hints) = f.read_with(cx, |f, _| (f.footer_buttons(), f.hint_line()));
    assert_eq!(
        buttons,
        vec![
            msg::push_group::BTN_NEXT.get().to_string(),
            msg::push_group::BTN_CANCEL.get().to_string()
        ],
        "Next comes before Cancel, as in the terminal UI"
    );
    assert_eq!(
        hints,
        msg::push_group::HINT_SELECT.get(),
        "the terminal UI's key line"
    );
    let table = select_table(cx);
    let rows = table.read_with(cx, |t, _| t.rows.clone());
    let names: Vec<(&str, &str, bool)> = rows
        .iter()
        .map(|r| (r.remote.as_str(), r.dest.as_str(), r.checked))
        .collect();
    assert_eq!(
        names,
        vec![("mirror", "main", false), ("origin", "main", true)],
        "each remote with the branch's name there; origin is main's upstream: ticked"
    );
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    assert!(
        v.debug_bounds("push-select-dest-1").is_some(),
        "the branch's name is drawn beside the remote"
    );
    assert!(
        !table.read_with(cx, |t, _| t.remember),
        "Remember starts off"
    );

    press(cx, window, "escape");
    assert!(!dialog_up(cx, window), "Esc closes the form");

    // Tick mirror (Space on the first row) and Remember (m), Enter: mirror becomes main's push target.
    open_select(cx, window, &ws);
    press(cx, window, "space");
    press(cx, window, "m");
    let table = select_table(cx);
    assert!(table.read_with(cx, |t, _| t.rows[0].checked && t.remember));
    press(cx, window, "enter");
    wait_until(cx, "mirror remembered", |_| {
        repo.try_git(&["config", "--get-all", "branch.main.gitpoulpi-push-to"])
            .is_some_and(|v| v.contains("mirror"))
    });
}

#[gpui_kit::test]
fn enter_shows_the_plan_and_ctrl_enter_runs_it(cx: &mut TestAppContext) {
    let repo = repo();
    repo.git(&["commit", "--allow-empty", "-q", "-m", "one more"]);
    let (window, ws) = open(cx, &repo);

    open_select(cx, window, &ws);
    press(cx, window, "enter");
    wait_until(cx, "the plan", |cx| {
        cx.update(|cx| gitpoulpi_desktop::push_plan::current(cx))
            .is_some_and(|t| t.read_with(cx, |t, _| t.ready()))
    });
    draw_frames(cx, window);
    let plan = cx
        .update(|cx| gitpoulpi_desktop::push_plan::current(cx))
        .unwrap();
    let rows = plan.read_with(cx, |t, _| t.row_texts());
    assert_eq!(
        rows,
        vec![(
            "origin".to_string(),
            format!("\u{2191}1 {}", msg::push_group::STATE_READY.get()),
            msg::push_group::ACTION_PUSH.get().to_string()
        )],
        "Remote / State / Action, the terminal UI's table"
    );
    let f = form(cx);
    let (title, buttons, hints) = f.read_with(cx, |f, _| {
        (f.spec().title.clone(), f.footer_buttons(), f.hint_line())
    });
    assert_eq!(title, msg::push_group::title_plan(1, "main"));
    assert_eq!(
        buttons,
        vec![
            msg::push_group::BTN_FETCH_AGAIN.get().to_string(),
            msg::push_group::BTN_SKIP_PROBLEMS.get().to_string(),
            msg::push_group::BTN_CANCEL.get().to_string(),
            msg::push_group::BTN_RUN.get().to_string(),
        ]
    );
    assert_eq!(hints, msg::push_group::HINT_PLAN.get());
    // `t` ticks the tags; Enter opens the action list and Esc closes the list, not the dialog.
    press(cx, window, "t");
    assert!(plan.read_with(cx, |t, _| t.tags), "t ticks the tags");
    press(cx, window, "t");
    press(cx, window, "enter");
    assert!(
        plan.read_with(cx, |t, _| t.list.is_some()),
        "Enter opens the list"
    );
    press(cx, window, "escape");
    assert!(
        plan.read_with(cx, |t, _| t.list.is_none()),
        "Esc closes the list"
    );
    assert!(dialog_up(cx, window), "the plan stays");
    // Ctrl+Enter runs: origin gets the commit.
    let local = repo.git(&["rev-parse", "main"]).trim().to_string();
    press(cx, window, "ctrl-enter");
    wait_until(cx, "the push", |_| {
        repo.git(&["ls-remote", "origin", "refs/heads/main"])
            .starts_with(&local)
    });
}
