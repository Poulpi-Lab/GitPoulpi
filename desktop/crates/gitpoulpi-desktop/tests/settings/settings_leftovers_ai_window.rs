//! The AI page's General tab through the real window, as the terminal UI lays it out: the code review
//! context rows under the Code review block, the privacy "Show all again" button (only while a request
//! is not shown) and the archive of the old presets (Show, Hide, Delete), each pressed with a real click.

#![cfg(feature = "ai")]

use crate::gesture_common::{bounds, click_at, reveal, settle};
use gitpoulpi_app::settings::{Control, Page};
use gitpoulpi_config::{Config, ConfigPaths};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::form_dialog::Chooser;
use gitpoulpi_desktop::settings::edit::Edit;
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_i18n::msg::{ai_page as t, ai_privacy as priv_t, review_options as msg};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Modifiers, TestAppContext};

const CONFIG: &str = r#"
[ai]
enabled = true

[ai.sent_preview]
commit_message = false

[[ai.legacy_presets]]
id = "old-1"
name = "Old message preset"
action = "commit_message"
profile = ""
system_prompt = "Write a short message\nthen the body"
"#;

fn open(
    cx: &mut TestAppContext,
) -> (
    AnyWindowHandle,
    ConfigPaths,
    tempfile::TempDir,
    gitpoulpi_testkit::FixtureRepo,
) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    std::fs::write(paths.config_file(), CONFIG).unwrap();
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, _ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(Page::Ai), w, cx);
    })
    .unwrap();
    settle(cx, window);
    (window, paths, dir, repo)
}

fn on_view<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut SettingsView, &mut gpui_kit::Window, &mut gpui_kit::Context<SettingsView>) -> R,
) -> R {
    let v = cx.update(|cx| settings::current(cx)).expect("open");
    let out = cx
        .update_window(window, |_, w, cx| v.update(cx, |v, cx| f(v, w, cx)))
        .unwrap();
    settle(cx, window);
    out
}

/// The label of every row of the page, in order.
fn labels(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<String> {
    on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .filter_map(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).map(|it| it.row.label.clone()),
                _ => None,
            })
            .collect()
    })
}

/// The line index of the row labelled `label`.
fn line_of(cx: &mut TestAppContext, window: AnyWindowHandle, label: &str) -> usize {
    on_view(cx, window, |v, _, _| {
        v.visible()
            .iter()
            .position(|l| match l {
                Vis::Item(p, i) => v.item(*p, *i).is_some_and(|it| it.row.label == label),
                _ => false,
            })
            .unwrap_or_else(|| panic!("no row `{label}`"))
    })
}

/// A real click on the first button of the row labelled `label`.
fn click_button(cx: &mut TestAppContext, window: AnyWindowHandle, label: &str) {
    let ix = line_of(cx, window, label);
    on_view(cx, window, |v, _, cx| v.select_row(ix, cx));
    let sel = format!("set-btn-{ix}-0");
    reveal(cx, window, &sel);
    let at = bounds(cx, window, &sel).center();
    click_at(cx, window, at, Modifiers::default());
}

fn config(paths: &ConfigPaths) -> Config {
    Config::load(&paths.config_file()).unwrap()
}

#[gpui_kit::test]
fn the_ai_general_tab_has_the_review_rows_the_show_all_button_and_the_old_presets(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let (window, paths, _dir, _repo) = open(cx);
    cx.update_window(window, |_, w, cx| {
        settings::current(cx).unwrap().update(cx, |v, cx| {
            v.set_sub_tab(settings::SubTab::General, w, cx);
        });
    })
    .unwrap();
    settle(cx, window);

    // ---- The code review context rows sit under the Code review block, in the terminal's order.
    let rows = labels(cx, window);
    let at = rows
        .iter()
        .position(|l| l == msg::RUN_LABEL.get())
        .expect("the run row");
    let want = [
        msg::RUN_LABEL.get(),
        msg::CLAUDE_LABEL.get(),
        msg::AGENTS_LABEL.get(),
        msg::EXTRA_LABEL.get(),
        gitpoulpi_i18n::msg::dialog::BROWSE.get(),
    ];
    assert_eq!(
        rows[at..at + want.len()],
        want,
        "the four review rows and Browse, in the terminal's order"
    );
    // The row before them is the Code review block's instructions.
    assert_eq!(rows[at - 1], t::CUSTOM_INSTRUCTIONS.get());

    // Run in the repository: a choice written as the word the config stores.
    let key = "ai.review.run_in_repository".to_string();
    on_view(cx, window, |v, w, cx| v.edit(&key, Edit::Index(1), w, cx));
    assert_eq!(
        config(&paths).ai.review.run_in_repository,
        gitpoulpi_config::RunInRepo::Yes
    );
    on_view(cx, window, |v, w, cx| {
        v.edit("ai.review.include_claude_md", Edit::Toggle(true), w, cx)
    });
    assert!(config(&paths).ai.review.include_claude_md);

    // Browse: the chooser answers a file, the Extra file row stores it.
    cx.update(|cx| {
        cx.set_global(Chooser(std::rc::Rc::new(|directories| {
            assert!(!directories, "Browse asks for a file");
            Some(std::path::PathBuf::from("/tmp/context-notes.md"))
        })))
    });
    click_button(cx, window, gitpoulpi_i18n::msg::dialog::BROWSE.get());
    assert_eq!(
        config(&paths).ai.review.extra_file,
        "/tmp/context-notes.md",
        "the click on Browse stored the chosen file"
    );
    let extra = on_view(cx, window, |v, _, _| {
        v.visible().iter().find_map(|l| match l {
            Vis::Item(p, i) => v
                .item(*p, *i)
                .filter(|it| it.row.label == msg::EXTRA_LABEL.get())
                .map(|it| it.row.control.clone()),
            _ => None,
        })
    });
    assert_eq!(
        extra,
        Some(Control::Text("/tmp/context-notes.md".to_string()))
    );

    // ---- Privacy: "Show all again" exists while a request is not shown, and turns them all on.
    assert!(rows.iter().any(|l| l == priv_t::SHOW_ALL_AGAIN.get()));
    assert!(!config(&paths).ai.sent_preview.all_shown());
    click_button(cx, window, priv_t::SHOW_ALL_AGAIN.get());
    assert!(config(&paths).ai.sent_preview.all_shown());
    assert!(
        !labels(cx, window)
            .iter()
            .any(|l| l == priv_t::SHOW_ALL_AGAIN.get()),
        "the button is gone once every request is shown"
    );
    assert_eq!(
        on_view(cx, window, |v, _, _| v.message().map(|m| m.text.clone())),
        Some(priv_t::SHOWN_ALL.get().to_string())
    );

    // ---- The archive of the old presets: heading, Show, the preset while open, Hide, Delete.
    let rows = labels(cx, window);
    let heading = rows
        .iter()
        .position(|l| l == t::LEGACY_HEADING.get())
        .expect("the archive heading");
    assert_eq!(rows[heading + 1], t::SHOW_LEGACY.get());
    assert_eq!(rows[heading + 2], t::DELETE_ARCHIVE.get());
    assert_eq!(rows.len(), heading + 3, "the archive closes the tab");
    click_button(cx, window, t::SHOW_LEGACY.get());
    let rows = labels(cx, window);
    assert_eq!(rows[heading + 1], t::HIDE_LEGACY.get());
    assert!(
        rows[heading + 2].starts_with("Old message preset ("),
        "the preset is listed read-only: {:?}",
        rows[heading + 2]
    );
    assert_eq!(rows[heading + 3], t::DELETE_ARCHIVE.get());
    click_button(cx, window, t::HIDE_LEGACY.get());
    assert_eq!(labels(cx, window).len(), heading + 3);
    click_button(cx, window, t::DELETE_ARCHIVE.get());
    assert!(config(&paths).ai.legacy_presets.is_empty());
    assert!(
        !labels(cx, window)
            .iter()
            .any(|l| l == t::LEGACY_HEADING.get()),
        "an empty archive has no block"
    );
}
