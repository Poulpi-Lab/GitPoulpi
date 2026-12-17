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

/// The Settings panel is up (a question over it does not close it).
fn is_open(cx: &mut TestAppContext, _window: AnyWindowHandle) -> bool {
    cx.update(|cx| settings::current(cx).is_some())
}

#[gpui_kit::test]
fn closing_settings_asks_before_dropping_a_workflow_draft(cx: &mut TestAppContext) {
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
    escape(cx, window);
    cx.update_window(window, |_, w, cx| dialogs::answer_open(1, w, cx))
        .unwrap();
    for _ in 0..40 {
        if !is_open(cx, window) {
            break;
        }
        settle(cx, 1);
    }
    assert!(!is_open(cx, window), "discarded and closed");
    open_settings(cx, window, Page::Workflow);
    assert!(
        !on_view(cx, window, |v, _, cx| v.workflow_dirty(cx)),
        "the draft was dropped"
    );
}

/// The key of the first visible row whose target is `want`.
fn key_of(cx: &mut TestAppContext, window: AnyWindowHandle, want: Target) -> String {
    on_view(cx, window, |v, _, _| {
        v.visible().iter().find_map(|l| match l {
            Vis::Item(p, i) => v
                .item(*p, *i)
                .filter(|it| it.row.target == want)
                .and_then(|it| it.key.clone()),
            _ => None,
        })
    })
    .unwrap_or_else(|| panic!("a row for {want:?}"))
}

/// The body of the question that is up.
fn question(cx: &mut TestAppContext) -> String {
    cx.update(|cx| dialogs::current(cx).map(|d| d.read(cx).spec().lines.join("\n")))
        .expect("a question is up")
}

/// Answers the question that is up with its answer `ix` (the click on that button).
fn answer(cx: &mut TestAppContext, window: AnyWindowHandle, ix: usize) {
    cx.update_window(window, |_, w, cx| dialogs::answer_open(ix, w, cx))
        .unwrap();
    for _ in 0..40 {
        settle(cx, 1);
        if cx.update(|cx| dialogs::current(cx)).is_none() {
            break;
        }
    }
}

#[gpui_kit::test]
fn closing_settings_also_asks_for_the_template_the_credentials_and_a_profile_without_email(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_app::settings::repo::RpTarget;
    use gitpoulpi_app::settings::repo_auth::RaTarget;
    use gitpoulpi_i18n::msg::settings_screen as screen;
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    // A profile with no author email: the terminal UI's warning item.
    std::fs::write(
        paths.config_file(),
        "[[profiles]]\nid = \"work\"\nname = \"Work\"\nauthor_name = \"A\"\nauthor_email = \"\"\n",
    )
    .unwrap();
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths), &Overrides::default()).unwrap());
    let (window, _ws) = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();

    // ---- The commit template: typed and not saved.
    open_settings(cx, window, Page::CommitTemplate);
    let summary = key_of(cx, window, Target::RepoPage(RpTarget::TemplateSummary));
    on_view(cx, window, |v, w, cx| v.type_in(&summary, "feat: ", w, cx));
    on_view(cx, window, |v, w, cx| v.set_page(Page::General, w, cx));
    escape(cx, window);
    assert!(is_open(cx, window), "the question keeps Settings open");
    assert_eq!(question(cx), screen::CLOSE_TEMPLATE.get());
    // "Go to it" lands on the template page.
    answer(cx, window, 0);
    assert!(is_open(cx, window));
    assert_eq!(
        on_view(cx, window, |v, _, _| v.page()),
        Page::CommitTemplate
    );
    // "Discard and close" drops the typed text.
    escape(cx, window);
    assert_eq!(question(cx), screen::CLOSE_TEMPLATE.get());
    answer(cx, window, 1);
    open_settings(cx, window, Page::CommitTemplate);
    assert!(
        !on_view(cx, window, |v, _, _| v.repo().unwrap().template.dirty),
        "the template edits were dropped"
    );

    // ---- SSH & credentials: an edited draft.
    open_settings(cx, window, Page::RepoAuth);
    settle(cx, 5);
    // A token command as the HTTPS source (System, Account, Helper, Token command), not saved.
    let source = key_of(cx, window, Target::RepoAuth(RaTarget::HttpsSource));
    on_view(cx, window, |v, w, cx| {
        v.edit(&source, Edit::Index(3), w, cx)
    });
    let command = key_of(cx, window, Target::RepoAuth(RaTarget::Command));
    on_view(cx, window, |v, w, cx| {
        v.type_in(&command, "echo secret-token", w, cx)
    });
    assert!(on_view(cx, window, |v, _, _| v.auth().dirty()));
    escape(cx, window);
    assert!(is_open(cx, window));
    assert_eq!(
        question(cx),
        gitpoulpi_i18n::msg::repo_auth::CLOSE_BODY.get()
    );
    // Cancel keeps the draft.
    answer(cx, window, 2);
    assert!(is_open(cx, window));
    assert!(on_view(cx, window, |v, _, _| v.auth().dirty()));
    escape(cx, window);
    answer(cx, window, 1);

    // ---- The profile without an author email: a warning, "Close anyway".
    open_settings(cx, window, Page::General);
    escape(cx, window);
    assert!(is_open(cx, window));
    assert_eq!(question(cx), screen::CLOSE_PROFILE.get());
    let second = cx.update(|cx| {
        dialogs::current(cx)
            .map(|d| d.read(cx).spec().choices[1].label.clone())
            .unwrap()
    });
    assert_eq!(second, screen::CLOSE_ANYWAY.get());
    // "Go to it" shows the Profiles page.
    answer(cx, window, 0);
    assert_eq!(on_view(cx, window, |v, _, _| v.page()), Page::Profiles);
    escape(cx, window);
    answer(cx, window, 1);
    for _ in 0..40 {
        if !is_open(cx, window) {
            break;
        }
        settle(cx, 1);
    }
    assert!(!is_open(cx, window), "Close anyway closes");
}
