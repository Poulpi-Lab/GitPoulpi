//! `--lang` chose the language for this run: Settings' Language row says so under its help, as the terminal
//! UI's row says it for `GITPOULPI_LANG`; started without it, the row has no such note. Opened with Ctrl+,
//! through the window.

use crate::commit_ops_common::{repo_with_side, wait_until};
use crate::gesture_common::settle;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::settings;
use gitpoulpi_i18n::{msg, Lang};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Keystroke, TestAppContext};

fn open(
    cx: &mut TestAppContext,
    lang: Option<Lang>,
) -> (
    AnyWindowHandle,
    Entity<Workspace>,
    tempfile::TempDir,
    gitpoulpi_testkit::FixtureRepo,
) {
    let repo = repo_with_side();
    let prefs = tempfile::tempdir().unwrap();
    let backend = gitpoulpi_desktop::daemon::Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| {
        app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(prefs.path())),
            &Overrides {
                lang,
                ..Overrides::default()
            },
        )
        .unwrap()
    });
    let (window, ws) = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    (window, ws, prefs, repo)
}

/// The Language row's help, read once Ctrl+, opened Settings.
fn language_help(cx: &mut TestAppContext, window: AnyWindowHandle) -> String {
    cx.update_window(window, |_, w, cx| {
        w.dispatch_keystroke(Keystroke::parse("ctrl-,").unwrap(), cx);
    })
    .unwrap();
    settle(cx, window);
    let view = cx
        .update(|cx| settings::current(cx))
        .expect("Ctrl+, opens Settings");
    cx.update(|cx| {
        let v = view.read(cx);
        v.item_of("ui.language")
            .or_else(|| v.item_of("desktop.ui.language"))
            .and_then(|(p, i)| v.item(p, i))
            .and_then(|it| it.row.help.clone())
            .expect("the Language row has its help")
    })
}

#[gpui_kit::test]
fn the_language_row_says_that_lang_on_the_command_line_wins(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::shared();
    let (window, _ws, _prefs, _repo) = open(cx, Some(Lang::En));
    let help = language_help(cx, window);
    assert!(
        help.ends_with(msg::settings::LANGUAGE_CLI_OVERRIDE.get()),
        "the note follows the help: {help}"
    );
}

#[gpui_kit::test]
fn without_lang_the_language_row_has_no_command_line_note(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::shared();
    let (window, _ws, _prefs, _repo) = open(cx, None);
    let help = language_help(cx, window);
    assert!(
        !help.contains(msg::settings::LANGUAGE_CLI_OVERRIDE.get()),
        "{help}"
    );
}
