//! The Workflow page of Settings through the real window: the draft is edited (template, a base, a hook),
//! nothing reaches a file until a Save button, "Save shared" writes the workflow file and "Only for me"
//! the repository's own state, a refused rule says why and writes nothing.
//!
//! The keymap and the language are process-wide, so this binary holds one test.

use gitpoulpi_app::settings::lists::ListOp;
use gitpoulpi_app::settings::workflow::{WfButton, WfTarget};
use gitpoulpi_app::settings::{Action, Control, Page, Target};
use gitpoulpi_config::{Config, ConfigPaths};
use gitpoulpi_core::workflow::WorkflowTemplate;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::edit::Edit;
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

fn on_view<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut SettingsView, &mut gpui_kit::Window, &mut gpui_kit::Context<SettingsView>) -> R,
) -> R {
    let v = cx
        .update(|cx| settings::current(cx))
        .expect("Settings is open");
    let out = cx
        .update_window(window, |_, w, cx| v.update(cx, |v, cx| f(v, w, cx)))
        .unwrap();
    cx.run_until_parked();
    out
}

fn key_of(cx: &mut TestAppContext, window: AnyWindowHandle, target: Target) -> String {
    let find = |v: &SettingsView| {
        v.visible().iter().find_map(|l| match l {
            Vis::Item(p, i) => v
                .item(*p, *i)
                .filter(|it| it.row.target == target)
                .and_then(|it| it.key.clone()),
            _ => None,
        })
    };
    // The row is on this tab or on the other one (the page has General and Rules).
    on_view(cx, window, |v, w, cx| {
        find(v).or_else(|| {
            let was = v.sub_tab();
            v.step_sub_tab(if was == settings::SubTab::List { -1 } else { 1 }, w, cx);
            let found = find(v);
            v.set_sub_tab(was, w, cx);
            found
        })
    })
    .unwrap_or_else(|| panic!("no row for {target:?}"))
}

fn settle(cx: &mut TestAppContext, turns: usize) {
    for _ in 0..turns {
        std::thread::sleep(std::time::Duration::from_millis(60));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn the_workflow_page_edits_a_draft_and_saves_it_where_asked(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    let config = Config::load(&paths.config_file()).unwrap_or_default();
    let shared =
        gitpoulpi_session::workflow_path_for(repo.root(), &config.session.per_repo_state_dir);
    let state_path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());

    cx.update_window(window, |_, w, cx| {
        let view = settings::open(Some(Page::Workflow), w, cx);
        view.update(cx, |v, cx| v.set_sub_tab(settings::SubTab::List, w, cx));
    })
    .unwrap();
    cx.run_until_parked();
    settle(cx, 4);
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::Workflow);
    assert!(on_view(cx, window, |v, _, _| v.list_pane().is_some()));

    // ---- A template replaces the definition in the draft; nothing is written.
    let template = key_of(cx, window, Target::Workflow(WfTarget::Template));
    on_view(cx, window, |v, w, cx| {
        v.edit(
            &template,
            Edit::Text(WorkflowTemplate::GitFlow.id().into()),
            w,
            cx,
        )
    });
    assert!(!shared.exists(), "a draft writes nothing");
    let bases = on_view(cx, window, |v, _, _| {
        v.list_pane().unwrap().spec.items.len()
    });
    assert!(bases >= 2, "the template filled the list: {bases}");

    // ---- Add a base, rename it; a name already taken is refused with the reason.
    on_view(cx, window, |v, w, cx| {
        v.list_op(ListOp::Add(Some(0)), w, cx)
    });
    let name = key_of(cx, window, Target::Workflow(WfTarget::BaseName));
    on_view(cx, window, |v, w, cx| v.type_in(&name, "release", w, cx));
    assert!(on_view(cx, window, |v, _, _| v.message().is_none()));
    on_view(cx, window, |v, w, cx| {
        v.list_op(ListOp::Add(Some(0)), w, cx)
    });
    let name = key_of(cx, window, Target::Workflow(WfTarget::BaseName));
    on_view(cx, window, |v, w, cx| v.type_in(&name, "release", w, cx));
    assert!(
        on_view(cx, window, |v, _, _| v.message().is_some()),
        "a taken name says why"
    );
    assert!(!shared.exists());

    // ---- A hook opens its multi-line editor from the keyboard (Enter on the row).
    on_view(cx, window, |v, _, cx| v.focus_list_line(cx));
    let hook = key_of(cx, window, Target::Workflow(WfTarget::HookAfterStart));
    assert!(on_view(cx, window, |v, _, _| v
        .item_of(&hook)
        .and_then(|(p, i)| v.item(p, i))
        .is_some_and(|it| matches!(it.row.control, Control::Area(_)))));
    on_view(cx, window, |v, w, cx| {
        v.open_hook_editor(WfTarget::HookAfterStart, w, cx)
    });
    assert!(cx
        .update_window(window, |_, w, cx| w.has_active_dialog(cx))
        .unwrap());
    cx.update_window(window, |_, w, cx| w.close_dialog(cx))
        .unwrap();
    cx.run_until_parked();

    // ---- "Only for me" writes the difference into the repository's own state, not the shared file.
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::Workflow(WfButton::SaveMine), w, cx)
    });
    assert!(!shared.exists(), "Only for me leaves the shared file alone");
    let state = gitpoulpi_session::RepoState::load(&state_path).unwrap();
    assert!(state.workflow.is_some(), "the override is stored");

    // ---- "Save shared" writes the workflow file and drops the override.
    on_view(cx, window, |v, w, cx| {
        v.list_op(ListOp::Add(Some(1)), w, cx)
    });
    on_view(cx, window, |v, w, cx| {
        v.press_action(Action::Workflow(WfButton::SaveShared), w, cx)
    });
    assert!(shared.exists(), "the shared file is written");
    let text = std::fs::read_to_string(&shared).unwrap();
    assert!(text.contains("release"), "{text}");
    let state = gitpoulpi_session::RepoState::load(&state_path).unwrap();
    assert!(state.workflow.is_none(), "the override is dropped");
}

/// The save bar of the Workflow page stays in view under the scrolling rows, as the terminal UI pins
/// it (`wf_sticky_rows`): a long General tab does not push it out of the window.
///
/// Falsified: with the bar left as the last scrolled row, `settings-pinned` is not drawn.
#[gpui_kit::test]
fn the_workflow_save_bar_stays_in_view_under_the_rows(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        let view = settings::open(Some(Page::Workflow), w, cx);
        view.update(cx, |v, cx| v.set_sub_tab(settings::SubTab::General, w, cx));
    })
    .unwrap();
    settle(cx, 4);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.update(|w, _| w.refresh());
    v.run_until_parked();
    let bar = v
        .debug_bounds("settings-pinned")
        .expect("the pinned save bar");
    let rows = v.debug_bounds("settings-rows").expect("the scrolling rows");
    let height = v.update(|w, _| w.viewport_size().height);
    assert!(
        bar.top() >= rows.bottom(),
        "under the rows: {bar:?} {rows:?}"
    );
    assert!(
        bar.bottom() <= height,
        "inside the window: {bar:?} {height:?}"
    );

    // A hook: its label on its own line, its commands indented under it ("(empty)"), as the terminal
    // UI's `area_lines`; a click on them opens the hook's editor.
    let hook_ix = on_view(cx, window, |v, _, _| {
        v.visible().iter().position(|l| match l {
            Vis::Item(p, i) => v
                .item(*p, *i)
                .is_some_and(|it| it.row.target == Target::Workflow(WfTarget::HookAfterStart)),
            _ => false,
        })
    })
    .expect("the After start hook row");
    let label_sel = format!("set-label-{hook_ix}");
    let hook_sel = format!("set-hook-{hook_ix}");
    crate::gesture_common::reveal(cx, window, &hook_sel);
    let label = crate::gesture_common::bounds(cx, window, &label_sel);
    let lines = crate::gesture_common::bounds(cx, window, &hook_sel);
    assert!(
        lines.top() >= label.bottom(),
        "under its label: {label:?} {lines:?}"
    );
    assert!(lines.left() > label.left(), "indented: {label:?} {lines:?}");
    // A blank line parts the two hooks, as the terminal UI's rows: under After start's commands come
    // its help line and that blank line, then Before finish (falsified: without the row's bottom room
    // Before finish follows the help line at once, 30 px under the commands).
    let next_ix = on_view(cx, window, |v, _, _| {
        v.visible().iter().position(|l| match l {
            Vis::Item(p, i) => v
                .item(*p, *i)
                .is_some_and(|it| it.row.target == Target::Workflow(WfTarget::HookBeforeFinish)),
            _ => false,
        })
    })
    .expect("the Before finish hook row");
    let next = crate::gesture_common::bounds(cx, window, &format!("set-label-{next_ix}"));
    assert!(
        next.top() - lines.bottom() >= gpui_kit::px(45.0),
        "a blank line between the hooks: {lines:?} {next:?}"
    );
    assert!(cx
        .update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
        .is_none());
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_click(lines.center(), gpui_kit::Modifiers::default());
    v.run_until_parked();
    assert!(
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some(),
        "the hook's editor opens"
    );
}
