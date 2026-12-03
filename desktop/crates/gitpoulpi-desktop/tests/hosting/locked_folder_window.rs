//! A working-tree update that leaves a folder another program holds (`Response::warnings`, see the terminal
//! UI's `op_warnings`): the status line says the operation's message followed by "Folder <x> left in place:
//! in use by another program", and the Activity Log lists the warning. A real checkout through the real
//! daemon of the window, on a fixture whose folder cannot be removed. Also: Ctrl+V and Shift+Insert into the
//! Activity Log's filter.

use crate::activity_common::*;
use crate::commit_ops_common::press;
use crate::gesture_common::drawn;
use crate::refs_ops_common::{local, run, select, wait_until, Opened};

use gitpoulpi_desktop::app::{self, Overrides};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::panels::activity::log_model::LogTab;
use gitpoulpi_desktop::{commands, panels::refs::SectionKind};
use gitpoulpi_testkit::contract::{locked_folder_fixture, Held};
use gitpoulpi_testkit::isolate_process_env;
use gpui_kit::{ClipboardItem, TestAppContext};

const SENTENCE: &str = "Folder legacy left in place: in use by another program";

fn open_locked(cx: &mut TestAppContext, repo: &gitpoulpi_testkit::FixtureRepo) -> Opened {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| {
        app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(prefs.path())),
            &Overrides::default(),
        )
        .unwrap()
    });
    std::mem::forget(prefs);
    let opened = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    let ws = opened.1.clone();
    wait_until(cx, "the branches", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .row_labels(SectionKind::Local)
                .iter()
                .any(|l| l == "next")
        })
    });
    opened
}

fn status(cx: &mut TestAppContext) -> String {
    cx.update(|cx| {
        commands::status::notice(cx)
            .map(|n| n.text)
            .unwrap_or_default()
    })
}

#[gpui_kit::test]
fn a_checkout_that_leaves_a_locked_folder_says_so_on_the_status_line_and_in_the_activity_log(
    cx: &mut TestAppContext,
) {
    isolate_process_env();
    let (repo, _next) = locked_folder_fixture();
    let (window, ws) = open_locked(cx, &repo);
    select(cx, &ws, local("next"));
    let held = Held::new(repo.root());
    run(cx, window, "palette.checkout_selected_ref");
    wait_until(cx, "the checkout", |_| {
        repo.git(&["symbolic-ref", "--short", "HEAD"]).trim() == "next"
    });
    drop(held);
    // The localized warning, as the terminal UI words it (a checkout has no message of its own: alone).
    wait_until(cx, "the warning on the status line", |cx| {
        status(cx).contains(SENTENCE)
    });
    assert_eq!(status(cx), SENTENCE);
    // The Activity Log lists it as a warning of this repository.
    let feed = ws.read_with(cx, |ws, _| ws.backend().host().feed());
    assert!(
        feed.iter().any(|e| e.level == gitpoulpi_log::Level::Warn
            && e.title == SENTENCE
            && e.repo.as_deref() == Some(repo.root())),
        "{:?}",
        feed.iter().map(|e| e.title.clone()).collect::<Vec<_>>()
    );
    run(cx, window, "nav_prefix.activity_log");
    let view = activity_view(cx);
    assert!(drawn(cx, window, "log-title"));
    assert!(
        view.read_with(cx, |v, _| v.all_text()).contains(SENTENCE),
        "the Activity Log shows the warning"
    );
}

#[gpui_kit::test]
fn the_activity_log_filter_takes_a_paste_on_one_line(cx: &mut TestAppContext) {
    isolate_process_env();
    let (repo, _next) = locked_folder_fixture();
    let (window, _ws) = open_locked(cx, &repo);
    run(cx, window, "nav_prefix.activity_log");
    let view = activity_view(cx);
    view.update(cx, |v, cx| v.set_tab(LogTab::App, cx));
    press(cx, window, "/");
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("mu\r\nst\u{7} show".into())));
    press(cx, window, "ctrl-v");
    assert_eq!(
        view.read_with(cx, |v, _| v.filter_cache.clone()),
        "must show"
    );
    press(cx, window, "ctrl-a");
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("tab".into())));
    press(cx, window, "shift-insert");
    assert_eq!(view.read_with(cx, |v, _| v.filter_cache.clone()), "tab");
}
