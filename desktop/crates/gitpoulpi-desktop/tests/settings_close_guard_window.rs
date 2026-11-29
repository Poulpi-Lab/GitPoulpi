//! Closing Settings with an unsaved Workflow draft asks first: Esc shows the question and keeps Settings,
//! Cancel keeps the draft, "Go to it" shows the page, "Discard and close" drops the draft and closes.
//! Without unsaved work Esc closes at once.
//!
//! The keymap and the language are process-wide, so this binary holds one test.

use gitpoulpi_app::settings::workflow::WfTarget;
use gitpoulpi_app::settings::{Page, Target};
use gitpoulpi_config::ConfigPaths;
use gitpoulpi_core::workflow::WorkflowTemplate;
use gitpoulpi_desktop::app::{self, Overrides};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::dialogs;
use gitpoulpi_desktop::settings::edit::Edit;
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Keystroke, TestAppContext};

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

fn settle(cx: &mut TestAppContext, turns: usize) {
    for _ in 0..turns {
        std::thread::sleep(std::time::Duration::from_millis(60));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
    }
}

fn escape(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.update_window(window, |_, w, cx| {
        w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
    })
    .unwrap();
    settle(cx, 2);
}

fn open_settings(cx: &mut TestAppContext, window: AnyWindowHandle, page: Page) {
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(page), w, cx);
    })
    .unwrap();
    settle(cx, 4);
}

/// Settings (or a question over it) is on screen.
fn is_open(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    cx.update_window(window, |_, w, cx| w.has_active_dialog(cx))
        .unwrap()
}

#[gpui_kit::test]
fn closing_settings_asks_before_dropping_a_workflow_draft(cx: &mut TestAppContext) {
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
    cx.update(|cx| app::init(cx, Some(paths), &Overrides::default()).unwrap());
    let (window, _ws) = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();

    // ---- Nothing unsaved: Esc closes at once.
    open_settings(cx, window, Page::General);
    escape(cx, window);
    assert!(!is_open(cx, window), "no unsaved work, no question");

    // ---- An edited draft: Esc asks and Settings stays.
    open_settings(cx, window, Page::Workflow);
    let template = on_view(cx, window, |v, _, _| {
        v.visible().iter().find_map(|l| match l {
            Vis::Item(p, i) => v
                .item(*p, *i)
                .filter(|it| it.row.target == Target::Workflow(WfTarget::Template))
                .and_then(|it| it.key.clone()),
            _ => None,
        })
    })
    .expect("the template row");
    on_view(cx, window, |v, w, cx| {
        v.edit(
            &template,
            Edit::Text(WorkflowTemplate::GitFlow.id().into()),
            w,
            cx,
        )
    });
    assert!(on_view(cx, window, |v, _, cx| v.workflow_dirty(cx)));
    escape(cx, window);
    assert!(is_open(cx, window), "the question keeps Settings open");
    assert!(cx.update(|cx| dialogs::current(cx)).is_some());

    // Cancel (the last answer): the draft and Settings stay.
    cx.update_window(window, |_, w, cx| dialogs::answer_open(2, w, cx))
        .unwrap();
    settle(cx, 2);
    assert!(is_open(cx, window));
    assert!(on_view(cx, window, |v, _, cx| v.workflow_dirty(cx)));

    // "Go to it" shows the Workflow page.
    on_view(cx, window, |v, w, cx| v.set_page(Page::General, w, cx));
    escape(cx, window);
    cx.update_window(window, |_, w, cx| dialogs::answer_open(0, w, cx))
        .unwrap();
    settle(cx, 3);
    assert!(is_open(cx, window));
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::Workflow);

    // "Discard and close" drops the draft and closes.
    settle(cx, 5);
    escape(cx, window);
    assert!(cx.update(|cx| dialogs::current(cx)).is_some(), "the question is up again");
    cx.update_window(window, |_, w, cx| dialogs::answer_open(1, w, cx))
        .unwrap();
    settle(cx, 3);
    assert!(!is_open(cx, window), "discarded and closed");
    open_settings(cx, window, Page::Workflow);
    assert!(
        !on_view(cx, window, |v, _, cx| v.workflow_dirty(cx)),
        "the draft was dropped"
    );
}
