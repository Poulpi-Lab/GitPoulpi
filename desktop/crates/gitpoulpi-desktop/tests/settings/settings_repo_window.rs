//! The repository pages of Settings through the real window: Git & encoding, Commit, Merge behavior,
//! Commit template, Sparse checkout, LFS and Conflict prevention. A repository row writes into the
//! repository's own file (never `config.toml`, never `tui.toml`), git's own settings go through the
//! daemon (one undo entry each), the lists of the conflict page go to `config.toml`.
//!
//! The keymap and the language are process-wide, so this binary holds one test.

use std::path::Path;

use gitpoulpi_app::settings::repo::{RepoField, RpTarget};
use gitpoulpi_app::settings::{Control, Page, Target};
use gitpoulpi_config::{Config, ConfigPaths};
use gitpoulpi_core::domain::Direction;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::commands;
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::settings::edit::Edit;
use gitpoulpi_desktop::settings::{self, SettingsView, Vis};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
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

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// The key of the row of the current page whose target matches.
fn key_where(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    want: impl Fn(&Target, &Control) -> bool,
) -> String {
    on_view(cx, window, |v, _, _| {
        v.visible().iter().find_map(|l| match l {
            Vis::Item(p, i) => v
                .item(*p, *i)
                .filter(|it| want(&it.row.target, &it.row.control))
                .and_then(|it| it.key.clone()),
            _ => None,
        })
    })
    .expect("the row is on the page")
}

fn settle(cx: &mut TestAppContext, turns: usize) {
    for _ in 0..turns {
        std::thread::sleep(std::time::Duration::from_millis(60));
        // Timers of the test executor only move when told to.
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
    }
}

fn open(cx: &mut TestAppContext, window: AnyWindowHandle, page: Page) {
    cx.update_window(window, |_, w, cx| {
        settings::open(Some(page), w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    // The daemon's answers (git's settings, the remotes) come in on the next turns.
    settle(cx, 5);
}

fn is_buttons(t: &Target, c: &Control) -> bool {
    matches!(t, Target::Action(_)) && matches!(c, Control::Buttons(_))
}

#[gpui_kit::test]
fn the_repository_pages_write_where_the_model_says(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("docs/a.txt", "a\n", "add docs")
        .unwrap()
        .build();
    let dir = tempfile::tempdir().unwrap();
    let paths = ConfigPaths::for_dir(dir.path());
    let backend = Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| app::init(cx, Some(paths.clone()), &Overrides::default()).unwrap());
    let (window, ws): (AnyWindowHandle, Entity<Workspace>) =
        cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    let state_path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());

    open(cx, window, Page::Commit);
    let pages = on_view(cx, window, |v, _, _| v.pages());
    for page in [
        Page::GitAndEncoding,
        Page::SparseCheckout,
        Page::Commit,
        Page::MergeBehavior,
        Page::CommitTemplate,
        Page::ConflictPrevention,
        Page::ConflictGlobal,
    ] {
        assert!(pages.contains(&page), "{page:?} is listed");
    }

    // ---- A repository toggle lands in the repository's file, and nowhere else.
    let key = key_where(cx, window, |t, _| {
        matches!(t, Target::Repo(RepoField::PushAfterCommit))
    });
    on_view(cx, window, |v, w, cx| {
        v.edit(&key, Edit::Toggle(true), w, cx)
    });
    assert!(on_view(cx, window, |v, _, _| v.message().is_none()));
    assert!(
        read(&state_path).contains("push_after_commit = true"),
        "{}",
        read(&state_path)
    );
    assert!(!read(&paths.config_file()).contains("push_after_commit"));
    assert!(!paths.tui_file().exists(), "tui.toml is never created");
    // The page shows what is stored now.
    let shown = on_view(cx, window, |v, _, _| {
        v.repo().map(|r| r.prefs.push_after_commit)
    });
    assert_eq!(shown, Some(Some(true)));

    // ---- Git & encoding: the encoding is the repository's; autocrlf is git's, through the daemon.
    on_view(cx, window, |v, w, cx| {
        v.set_page(Page::GitAndEncoding, w, cx)
    });
    let enc = key_where(cx, window, |t, _| {
        matches!(t, Target::Repo(RepoField::Encoding))
    });
    on_view(cx, window, |v, w, cx| v.edit(&enc, Edit::Index(2), w, cx));
    assert!(
        read(&state_path).contains("encoding = \"windows-1252\""),
        "{}",
        read(&state_path)
    );
    let crlf = key_where(cx, window, |t, _| {
        matches!(t, Target::Repo(RepoField::AutoCrlf))
    });
    let git_value = || {
        repo.try_git(&["config", "--local", "core.autocrlf"])
            .map(|v| v.trim().to_string())
    };
    let before = git_value();
    assert_ne!(
        before.as_deref(),
        Some("true"),
        "the fixture does not set it to true"
    );
    on_view(cx, window, |v, w, cx| v.edit(&crlf, Edit::Index(1), w, cx));
    settle(cx, 10);
    assert_eq!(
        git_value().as_deref(),
        Some("true"),
        "the daemon wrote core.autocrlf"
    );
    // One undo entry takes it back.
    for _ in 0..40 {
        if ws.read_with(cx, |ws, _| ws.backend().can_undo_redo(Direction::Undo)) {
            break;
        }
        settle(cx, 1);
    }
    cx.update_window(window, |_, w, cx| commands::run_id("global.undo", w, cx))
        .unwrap();
    settle(cx, 10);
    assert_eq!(git_value(), before, "Undo restores core.autocrlf");

    // ---- Commit template: typed fields are saved to the file the page names.
    on_view(cx, window, |v, w, cx| {
        v.set_page(Page::CommitTemplate, w, cx)
    });
    let summary = key_where(cx, window, |t, _| {
        matches!(t, Target::RepoPage(RpTarget::TemplateSummary))
    });
    on_view(cx, window, |v, w, cx| v.type_in(&summary, "feat: ", w, cx));
    let save = key_where(cx, window, is_buttons);
    on_view(cx, window, |v, w, cx| v.press_key(&save, 0, w, cx));
    let template = on_view(cx, window, |v, _, _| {
        v.repo().unwrap().template.path.clone()
    });
    assert!(read(&template).starts_with("feat:"), "{template:?}");

    // ---- Sparse checkout: a typed list is applied by the daemon.
    on_view(cx, window, |v, w, cx| {
        v.set_page(Page::SparseCheckout, w, cx)
    });
    let dirs = key_where(cx, window, |t, _| {
        matches!(t, Target::RepoPage(RpTarget::SparsePaths))
    });
    on_view(cx, window, |v, w, cx| v.type_in(&dirs, "docs", w, cx));
    let apply = key_where(cx, window, is_buttons);
    on_view(cx, window, |v, w, cx| v.press_key(&apply, 0, w, cx));
    settle(cx, 15);
    assert_eq!(
        repo.try_git(&["sparse-checkout", "list"])
            .as_deref()
            .map(str::trim),
        Some("docs"),
        "the daemon applied the sparse checkout"
    );
    let on = on_view(cx, window, |v, _, _| v.repo().map(|r| r.sparse.enabled));
    assert_eq!(on, Some(true), "the page read the state again");

    // ---- Conflict prevention: a named list is the global config's, the choice is the repository's.
    on_view(cx, window, |v, w, cx| {
        v.set_page(Page::ConflictGlobal, w, cx)
    });
    let new_list = key_where(cx, window, |t, _| {
        matches!(t, Target::RepoPage(RpTarget::ConflictListNew))
    });
    on_view(cx, window, |v, w, cx| v.type_in(&new_list, "core", w, cx));
    assert!(Config::load(&paths.config_file())
        .unwrap()
        .conflict_prevention
        .lists
        .contains_key("core"));
    on_view(cx, window, |v, w, cx| {
        v.set_page(Page::ConflictPrevention, w, cx)
    });
    let source = key_where(cx, window, |t, _| {
        matches!(t, Target::RepoPage(RpTarget::BaseSource))
    });
    // Default, "core", Own list: pick the named list.
    on_view(cx, window, |v, w, cx| {
        v.edit(&source, Edit::Index(1), w, cx)
    });
    assert!(
        read(&state_path).contains("conflict_base_list = \"core\""),
        "{}",
        read(&state_path)
    );
    assert!(!read(&paths.config_file()).contains("conflict_base_list"));
    assert!(!paths.tui_file().exists());
}
