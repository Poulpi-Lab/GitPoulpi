//! The menus of the commit's changed files (the terminal UI's `pane_menu`), driven with real right clicks and
//! clicks on the drawn rows: a file's rows in the TUI's order with its separators, a folder row's menu in Tree
//! mode, the empty area under the list, "Treat as" waiting for git's answer, and "Open with" / "Edit image
//! in" in both a commit file's menu and the working-tree file's.

use crate::commit_ops_common;
use crate::gesture_common;
use gpui_kit::AppContext as _;

use std::sync::Mutex;

use commit_ops_common::{answer, dialog_open, open, wait_until, Opened, NONE};
use gesture_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::commands::file_ops;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A PNG's signature and a NUL: binary to anyone.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
const PDF: &[u8] = b"%PDF-1.4\n\0\0\0";

/// The last commit adds src/a.txt, src/deep/b.txt, top.txt, pic.png, doc.pdf and data.dat (text that a
/// `.gitattributes` rule makes binary).
fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let root = repo.root();
    std::fs::create_dir_all(root.join("src/deep")).unwrap();
    std::fs::write(root.join("src/a.txt"), "alpha\n").unwrap();
    std::fs::write(root.join("src/deep/b.txt"), "beta\n").unwrap();
    std::fs::write(root.join("top.txt"), "top\n").unwrap();
    std::fs::write(root.join("pic.png"), PNG).unwrap();
    std::fs::write(root.join("doc.pdf"), PDF).unwrap();
    std::fs::write(root.join("data.dat"), "looks like text\n").unwrap();
    std::fs::write(root.join(".gitattributes"), "*.dat binary\n").unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "add the files"]);
    repo
}

fn prefs_dir() -> std::path::PathBuf {
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    let path = dir.path().to_path_buf();
    std::mem::forget(dir);
    path
}

/// The window on the last commit, its files listed (Path mode).
fn on_commit(cx: &mut TestAppContext, repo: &FixtureRepo) -> Opened {
    let opened = open(cx, repo.root(), &prefs_dir());
    let (window, ws) = (opened.0, opened.1.clone());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 2
    });
    commit_ops_common::remember_all(cx, &ws);
    let head = commit_ops_common::oid(repo, "HEAD");
    commit_ops_common::select(cx, &ws, head);
    wait_until(cx, "the files", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).commit_file_paths().len() >= 7
        })
    });
    settle(cx, window);
    opened
}

fn row_of(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    path: &str,
) -> String {
    let ix = ws.read_with(cx, |ws, cx| {
        ws.right
            .read(cx)
            .commit_row_paths()
            .iter()
            .position(|p| p == path)
            .unwrap_or_else(|| panic!("{path} is not listed"))
    });
    format!("cfiles-row-{ix}")
}

/// The open menu's rows with the glyph in front taken off (`"x  Label"` is `"Label"`); a separator is `""`.
fn rows(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> Vec<String> {
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("a menu is open");
    menu.read_with(cx, |m, _| {
        m.labels()
            .into_iter()
            .map(|l| match l.split_once("  ") {
                Some((glyph, rest)) if glyph.chars().count() <= 2 => rest.to_string(),
                _ => l,
            })
            .collect()
    })
}

fn menu_open(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> bool {
    ws.read_with(cx, |ws, _| ws.ref_menu().is_some())
}

/// Clicks the row of the open menu whose label (glyph off) is `label`.
fn click_menu_row(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    label: &str,
) {
    let all = rows(cx, ws);
    let ix = all
        .iter()
        .position(|l| l == label)
        .unwrap_or_else(|| panic!("no `{label}` row in {all:?}"));
    // The deepest level's row: a submenu opens beside its parent.
    let sel = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("a menu is open")
        .read_with(cx, |m, _| m.row_selector(ix));
    let p = centre(cx, window, &sel);
    click_at(cx, window, p, NONE);
}

fn right_click_path(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    path: &str,
) {
    let sel = row_of(cx, ws, path);
    right_click_row(cx, window, &sel);
}

fn right_click_row(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    let p = centre(cx, window, sel);
    right_click_at(cx, window, p);
}

/// Waits for git's answer (the placeholder row of "Treat as" is replaced in place).
fn wait_for_answer(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) {
    wait_until(cx, "git's binary answer", |cx| {
        !rows(cx, ws).iter().any(|l| l.contains("(checking...)"))
    });
}

#[gpui_kit::test]
fn a_text_files_menu_is_the_terminal_uis_list_with_its_separators(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    let sel = row_of(cx, &ws, "src/a.txt");
    right_click_row(cx, window, &sel);
    wait_for_answer(cx, &ws);
    let got = rows(cx, &ws);
    let editor = got
        .iter()
        .find(|l| l.starts_with("Open in"))
        .cloned()
        .expect("an Open in row");
    let want: Vec<&str> = vec![
        "Open diff",
        "Open file",
        "Diff against working tree",
        "File history",
        "File blame",
        "",
        &editor,
        "Open in default program",
        "Show in folder",
        "Edit file",
        "",
        "Copy file path",
        "Copy full file path",
        "Create patch from this file...",
        "",
        "Ignore",
        "Treat as binary",
        "Convert",
        "",
        "Restore file from this commit",
        "Delete file...",
    ];
    // The row texts come from the same i18n keys as the terminal UI; the shape is what is pinned here.
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (ix, (g, w)) in got.iter().zip(&want).enumerate() {
        if w.is_empty() {
            assert!(g.is_empty(), "row {ix} is a separator: {got:?}");
        } else {
            assert!(!g.is_empty(), "row {ix} is not a separator: {got:?}");
        }
    }
    assert_eq!(got[0], gitpoulpi_i18n::msg::commit_files::OPEN_DIFF.get());
    assert_eq!(got[1], gitpoulpi_i18n::msg::pane_menu::OPEN_FILE.get());
    assert_eq!(
        got[2],
        gitpoulpi_i18n::msg::pane_menu::DIFF_WORKING_TREE.get()
    );
    assert_eq!(
        got[3],
        gitpoulpi_i18n::msg::status_pane::FA_FILE_HISTORY.get()
    );
    assert_eq!(
        got[4],
        gitpoulpi_i18n::msg::status_pane::FA_FILE_BLAME.get()
    );
    assert_eq!(
        got[7],
        gitpoulpi_i18n::msg::status_pane::FA_OPEN_IN_DEFAULT.get()
    );
    assert_eq!(
        got[8],
        gitpoulpi_i18n::msg::status_pane::FA_SHOW_IN_FOLDER.get()
    );
    assert_eq!(got[9], gitpoulpi_i18n::msg::status_pane::FA_EDIT_FILE.get());
    assert_eq!(
        got[11],
        gitpoulpi_i18n::msg::status_pane::FA_COPY_PATH.get()
    );
    assert_eq!(
        got[12],
        gitpoulpi_i18n::msg::pane_menu::COPY_FULL_PATH.get()
    );
    assert_eq!(
        got[13],
        gitpoulpi_i18n::msg::status_pane::FA_CREATE_PATCH.get()
    );
    assert_eq!(got[15], gitpoulpi_i18n::msg::status_pane::FM_IGNORE.get());
    assert_eq!(
        got[16],
        gitpoulpi_i18n::msg::status_pane::FM_TREAT_BINARY.get()
    );
    assert_eq!(got[17], gitpoulpi_i18n::msg::pane_menu::CONVERT.get());
    assert_eq!(got[19], gitpoulpi_i18n::msg::pane_menu::RESTORE.get());
    assert_eq!(
        got[20],
        gitpoulpi_i18n::msg::status_pane::FA_DELETE_FILE.get()
    );
}

#[gpui_kit::test]
fn treat_as_and_convert_use_gits_answer_not_the_content(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::{pane_menu as pm, status_pane as sp};
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    // `data.dat` is text to the eye but `*.dat binary` makes git call it binary.
    let sel = row_of(cx, &ws, "data.dat");
    right_click_row(cx, window, &sel);
    // The rows keep their places while git answers: the placeholder is the Treat row, Convert is grayed.
    let first = rows(cx, &ws);
    assert!(
        first.iter().any(|l| l == sp::FM_TREAT_PENDING.get())
            || first.iter().any(|l| l == sp::FM_TREAT_TEXT.get()),
        "{first:?}"
    );
    wait_until(cx, "git's answer", |cx| {
        rows(cx, &ws).iter().any(|l| l == sp::FM_TREAT_TEXT.get())
    });
    let got = rows(cx, &ws);
    assert!(
        !got.iter().any(|l| l == sp::FM_TREAT_BINARY.get()),
        "a binary file offers Text: {got:?}"
    );
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    let convert = got.iter().position(|l| l == pm::CONVERT.get()).unwrap();
    assert_eq!(
        menu.read_with(cx, |m, _| m.refusal(convert)).as_deref(),
        Some(pm::BINARY_FILE.get()),
        "Convert says why it is off"
    );
    // The submenu offers the file and its extension.
    let treat = got
        .iter()
        .position(|l| l == sp::FM_TREAT_TEXT.get())
        .unwrap();
    let p = centre(cx, window, &format!("ref-menu-row-{treat}"));
    click_at(cx, window, p, NONE);
    let sub = rows(cx, &ws);
    assert_eq!(
        sub,
        vec![sp::fm_treat_name("data.dat"), sp::fm_ignore_ext("dat")]
    );
}

#[gpui_kit::test]
fn copy_open_and_history_rows_do_what_they_say(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::{commit_files, pane_menu as pm, status_pane as sp};
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    let sel = row_of(cx, &ws, "src/a.txt");

    right_click_row(cx, window, &sel);
    click_menu_row(cx, window, &ws, sp::FA_COPY_PATH.get());
    assert_eq!(
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
        Some("src/a.txt")
    );
    assert!(!menu_open(cx, &ws), "a click on a row closes the menu");

    right_click_row(cx, window, &sel);
    click_menu_row(cx, window, &ws, pm::COPY_FULL_PATH.get());
    // With the system's own separators, whatever git's paths use.
    let full = repo.root().join("src").join("a.txt");
    let full = full.to_string_lossy().into_owned();
    assert_eq!(
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
        Some(full.as_str())
    );

    right_click_row(cx, window, &sel);
    click_menu_row(cx, window, &ws, commit_files::OPEN_DIFF.get());
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });

    right_click_row(cx, window, &sel);
    click_menu_row(cx, window, &ws, sp::FA_FILE_HISTORY.get());
    wait_until(cx, "the history", |cx| {
        ws.read_with(cx, |ws, _| ws.view_open())
    });
}

#[gpui_kit::test]
fn restore_asks_and_puts_the_commits_version_back(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::pane_menu as pm;
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    std::fs::write(repo.root().join("top.txt"), "edited later\n").unwrap();
    let sel = row_of(cx, &ws, "top.txt");
    right_click_row(cx, window, &sel);
    click_menu_row(cx, window, &ws, pm::RESTORE.get());
    assert!(dialog_open(cx, window), "Restore asks first");
    answer(cx, window, 0);
    wait_until(cx, "the file restored", |_| {
        std::fs::read_to_string(repo.root().join("top.txt")).unwrap() == "top\n"
    });
}

#[gpui_kit::test]
fn delete_asks_and_ignore_writes_the_rule(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::status_pane as sp;
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    let sel = row_of(cx, &ws, "top.txt");
    right_click_row(cx, window, &sel);
    click_menu_row(cx, window, &ws, sp::FM_IGNORE.get());
    // The submenu: this file, then its extension.
    assert_eq!(
        rows(cx, &ws),
        vec![sp::fm_ignore_name("top.txt"), sp::fm_ignore_ext("txt")]
    );
    click_menu_row(cx, window, &ws, &sp::fm_ignore_ext("txt"));
    // Every rule row asks which file it goes into first (the terminal UI's picker).
    wait_until(cx, "the file picker", |cx| dialog_open(cx, window));
    answer(cx, window, 0);
    wait_until(cx, "the rule", |_| {
        std::fs::read_to_string(repo.root().join(".gitignore")).is_ok_and(|t| t.contains("*.txt"))
    });

    right_click_row(cx, window, &sel);
    click_menu_row(cx, window, &ws, sp::FA_DELETE_FILE.get());
    assert!(dialog_open(cx, window), "Delete asks first");
    answer(cx, window, 0);
    wait_until(cx, "the file gone", |_| {
        !repo.root().join("top.txt").exists()
    });
}

#[gpui_kit::test]
fn convert_rewrites_the_line_endings_of_the_file_on_disk(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::pane_menu as pm;
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    let sel = row_of(cx, &ws, "src/a.txt");
    right_click_row(cx, window, &sel);
    wait_for_answer(cx, &ws);
    click_menu_row(cx, window, &ws, pm::CONVERT.get());
    assert_eq!(
        rows(cx, &ws),
        vec![
            pm::CONVERT_ENCODING.get().to_string(),
            pm::CONVERT_EOL.get().to_string(),
            pm::CONVERT_INDENT.get().to_string()
        ]
    );
    click_menu_row(cx, window, &ws, pm::CONVERT_EOL.get());
    click_menu_row(cx, window, &ws, "CRLF");
    wait_until(cx, "CRLF", |_| {
        std::fs::read(repo.root().join("src/a.txt")).unwrap() == b"alpha\r\n"
    });
}

#[gpui_kit::test]
fn a_file_gone_from_the_working_tree_grays_its_disk_rows_with_the_reason(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::pane_menu as pm;
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    std::fs::remove_file(repo.root().join("top.txt")).unwrap();
    let sel = row_of(cx, &ws, "top.txt");
    right_click_row(cx, window, &sel);
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    let all = rows(cx, &ws);
    for label in [
        pm::DIFF_WORKING_TREE.get(),
        gitpoulpi_i18n::msg::status_pane::FA_OPEN_IN_DEFAULT.get(),
        gitpoulpi_i18n::msg::status_pane::FA_SHOW_IN_FOLDER.get(),
        gitpoulpi_i18n::msg::status_pane::FA_EDIT_FILE.get(),
        gitpoulpi_i18n::msg::status_pane::FA_DELETE_FILE.get(),
    ] {
        let ix = all.iter().position(|l| l == label).unwrap();
        assert_eq!(
            menu.read_with(cx, |m, _| m.refusal(ix)).as_deref(),
            Some(pm::NOT_IN_TREE.get()),
            "{label}"
        );
    }
}

#[gpui_kit::test]
fn a_folder_row_of_the_tree_has_the_terminal_uis_folder_menu(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::{pane_menu as pm, status_pane as sp, tree_fold as tf};
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    let p = centre(cx, window, "m-tree");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the tree", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right
                .read(cx)
                .commit_row_paths()
                .iter()
                .any(|p| p == "src")
        })
    });
    settle(cx, window);
    let sel = row_of(cx, &ws, "src");
    right_click_row(cx, window, &sel);
    let got = rows(cx, &ws);
    let want = vec![
        sp::FO_OPEN.get().to_string(),
        sp::FA_COPY_PATH.get().to_string(),
        pm::COPY_FULL_PATH.get().to_string(),
        String::new(),
        sp::fo_ignore_named("src/"),
        sp::FO_TREAT.get().to_string(),
        pm::CONVERT.get().to_string(),
        String::new(),
        sp::FO_CREATE_PATCH.get().to_string(),
        sp::FO_CREATE_FILE.get().to_string(),
        String::new(),
        tf::EXPAND_BELOW.get().to_string(),
        tf::COLLAPSE_BELOW.get().to_string(),
    ];
    assert_eq!(got, want);
    // Collapse below hides what is under src, Expand below shows it again.
    let before = ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_row_paths().len());
    click_menu_row(cx, window, &ws, tf::COLLAPSE_BELOW.get());
    let after = ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_row_paths().len());
    assert!(after < before, "{after} < {before}");
    settle(cx, window);
    let sel = row_of(cx, &ws, "src");
    right_click_row(cx, window, &sel);
    click_menu_row(cx, window, &ws, tf::EXPAND_BELOW.get());
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_row_paths().len()),
        before
    );
    // The folder's path is copied.
    settle(cx, window);
    let sel = row_of(cx, &ws, "src");
    right_click_row(cx, window, &sel);
    click_menu_row(cx, window, &ws, sp::FA_COPY_PATH.get());
    assert_eq!(
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
        Some("src")
    );
    // Create a file in this folder asks for the name.
    right_click_path(cx, window, &ws, "src");
    click_menu_row(cx, window, &ws, sp::FO_CREATE_FILE.get());
    assert!(dialog_open(cx, window));
}

#[gpui_kit::test]
fn a_folder_rows_ignore_and_treat_rows_write_their_rules(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::status_pane as sp;
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    let p = centre(cx, window, "m-tree");
    click_at(cx, window, p, NONE);
    settle(cx, window);
    let sel = row_of(cx, &ws, "src");
    right_click_row(cx, window, &sel);
    click_menu_row(cx, window, &ws, &sp::fo_ignore_named("src/"));
    wait_until(cx, "the file picker", |cx| dialog_open(cx, window));
    answer(cx, window, 0);
    wait_until(cx, "the rule", |_| {
        std::fs::read_to_string(repo.root().join(".gitignore")).is_ok_and(|t| t.contains("src/"))
    });
    right_click_path(cx, window, &ws, "src");
    click_menu_row(cx, window, &ws, sp::FO_TREAT.get());
    assert_eq!(
        rows(cx, &ws),
        vec![
            sp::FO_TREAT_BINARY.get().to_string(),
            sp::FO_TREAT_TEXT.get().to_string()
        ]
    );
    click_menu_row(cx, window, &ws, sp::FO_TREAT_BINARY.get());
    wait_until(cx, "the file picker", |cx| dialog_open(cx, window));
    answer(cx, window, 0);
    wait_until(cx, "the attribute", |_| {
        std::fs::read_to_string(repo.root().join(".gitattributes"))
            .is_ok_and(|t| t.contains("src/"))
    });
}

#[gpui_kit::test]
fn the_empty_area_under_the_files_offers_create_file_the_repo_folder_and_the_folds(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::{pane_menu as pm, status_pane as sp, tree_fold as tf};
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    // Below the last row: the list's own area is taller than its seven rows.
    let b = bounds(cx, window, "cfiles-area");
    let p = gpui_kit::Point::new(b.center().x, b.origin.y + b.size.height - gpui_kit::px(4.0));
    right_click_at(cx, window, p);
    assert_eq!(
        rows(cx, &ws),
        vec![
            sp::EMPTY_CREATE_FILE.get().to_string(),
            pm::OPEN_REPO.get().to_string(),
            String::new(),
            tf::EXPAND_ALL.get().to_string(),
            tf::COLLAPSE_ALL.get().to_string(),
        ]
    );
    let _ = StatusSection::Unstaged;
}

// -- Open with / Edit image in -------------------------------------------------------------------------

static SPAWNED: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());

fn fake_apps(_probe: &str) -> gitpoulpi_config::os_apps::Found {
    gitpoulpi_config::os_apps::Found {
        apps: vec![
            gitpoulpi_config::os_apps::OsApp {
                name: "Viewer".into(),
                command: "viewer ${file}".into(),
                key: "viewer".into(),
                default: true,
            },
            gitpoulpi_config::os_apps::OsApp {
                name: "Reader".into(),
                command: "reader ${file}".into(),
                key: "reader".into(),
                default: false,
            },
        ],
        textual: false,
    }
}

#[gpui_kit::test]
fn a_commit_pdf_offers_open_with_and_a_picture_edit_image_in_and_a_text_file_neither(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::{image_edit_in, open_with};
    gitpoulpi_desktop::open_with::set_discover(fake_apps);
    file_ops::set_spawner(|argv, _| {
        SPAWNED.lock().unwrap().push(argv.to_vec());
        Ok(())
    });
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    // The row sits between "Open in default program" and "Show in folder", as in the terminal UI.
    let between = |got: &[String], row: &str| {
        let at = got.iter().position(|l| l == row).expect(row);
        got[at - 1] == gitpoulpi_i18n::msg::status_pane::FA_OPEN_IN_DEFAULT.get()
            && got[at + 1] == gitpoulpi_i18n::msg::status_pane::FA_SHOW_IN_FOLDER.get()
    };
    right_click_path(cx, window, &ws, "doc.pdf");
    let got = rows(cx, &ws);
    assert!(between(&got, open_with::MENU.get()), "{got:?}");
    assert!(!got.iter().any(|l| l == image_edit_in::MENU.get()));
    // The list of programs, the default marked; the pick starts it on the commit's copy.
    click_menu_row(cx, window, &ws, open_with::MENU.get());
    wait_until(cx, "the copy to be read", |cx| dialog_open(cx, window));
    answer(cx, window, 1);
    wait_until(cx, "the program started", |_| {
        SPAWNED
            .lock()
            .unwrap()
            .iter()
            .any(|argv| argv.first().map(String::as_str) == Some("reader"))
    });
    let started = SPAWNED
        .lock()
        .unwrap()
        .iter()
        .find(|a| a[0] == "reader")
        .cloned()
        .unwrap();
    assert!(started[1].ends_with("doc.pdf"), "{started:?}");
    // The commit's version is a read-only copy, never the working file.
    assert!(
        !started[1].starts_with(repo.root().to_str().unwrap()),
        "{started:?}"
    );
    let meta = std::fs::metadata(&started[1]).unwrap();
    assert!(meta.permissions().readonly());

    right_click_path(cx, window, &ws, "pic.png");
    let got = rows(cx, &ws);
    assert!(between(&got, image_edit_in::MENU.get()), "{got:?}");
    assert!(!got.iter().any(|l| l == open_with::MENU.get()));
    // Close it (Escape) and check a text file has neither.
    press(cx, window, "escape");
    right_click_path(cx, window, &ws, "top.txt");
    let got = rows(cx, &ws);
    assert!(!got
        .iter()
        .any(|l| l == open_with::MENU.get() || l == image_edit_in::MENU.get()));
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &'static str) {
    commit_ops_common::press(cx, window, keys)
}

#[gpui_kit::test]
fn every_rule_row_asks_which_file_it_goes_into_and_escape_writes_nothing(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::{overlays as ov, status_pane as sp};
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    let sel = row_of(cx, &ws, "src/a.txt");
    right_click_row(cx, window, &sel);
    click_menu_row(cx, window, &ws, sp::FM_IGNORE.get());
    click_menu_row(cx, window, &ws, &sp::fm_ignore_name("a.txt"));
    wait_until(cx, "the file picker", |cx| dialog_open(cx, window));
    // The title counts the rows, the root file is the first (the default), then the folder's own, then the
    // per-clone file; the hint is the terminal UI's, and the picker has the typed filter field.
    let look = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let p = gitpoulpi_desktop::commands::picker::current(cx)
                .expect("the picker is open")
                .read(cx);
            (
                p.title_text(),
                p.rows()
                    .iter()
                    .map(|r| r.label.to_string())
                    .collect::<Vec<_>>(),
                p.footer_text().map(|t| t.to_string()),
            )
        })
    };
    let (title, rows, footer) = look(cx);
    let total = rows.len();
    assert_eq!(total, 3, "{rows:?}");
    assert_eq!(title, ov::rule_file_title_ignore(total, total));
    assert_eq!(footer.as_deref(), Some(ov::RULE_FILE_PICKER_HINT.get()));
    assert!(rows[0].starts_with(".gitignore"));
    assert!(rows[1].starts_with("src/.gitignore"));
    assert!(rows[2].starts_with(".git/info/exclude"));
    // Typing narrows the rows, the title counts them (shown / total).
    let picker = cx
        .update(|cx| gitpoulpi_desktop::commands::picker::current(cx))
        .unwrap();
    cx.update_window(window, |_, w, cx| {
        picker.update(cx, |p, cx| p.set_query("exclude", w, cx))
    })
    .unwrap();
    cx.run_until_parked();
    let (title, rows, _) = look(cx);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].starts_with(".git/info/exclude"), "{rows:?}");
    assert_eq!(title, ov::rule_file_title_ignore(1, 3));
    // A text nothing matches leaves no row (the empty line of the terminal UI).
    cx.update_window(window, |_, w, cx| {
        picker.update(cx, |p, cx| p.set_query("zzzzq", w, cx))
    })
    .unwrap();
    cx.run_until_parked();
    assert!(look(cx).1.is_empty());
    // Escape writes nothing.
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window));
    assert!(
        std::fs::read_to_string(repo.root().join(".gitignore")).is_err(),
        "nothing was written"
    );
    // The folder's own file receives the rule.
    right_click_row(cx, window, &sel);
    click_menu_row(cx, window, &ws, sp::FM_IGNORE.get());
    click_menu_row(cx, window, &ws, &sp::fm_ignore_name("a.txt"));
    wait_until(cx, "the file picker", |cx| dialog_open(cx, window));
    answer(cx, window, 1);
    wait_until(cx, "the rule in the folder's file", |_| {
        std::fs::read_to_string(repo.root().join("src/.gitignore"))
            .is_ok_and(|t| t.contains("a.txt"))
    });
    assert!(std::fs::read_to_string(repo.root().join(".gitignore")).is_err());
}

#[gpui_kit::test]
fn ctrl_and_shift_click_gather_the_commits_files_and_a_right_click_inside_opens_the_selection_menu(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::{pane_menu as pm, status_pane as sp};
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    let picked = |cx: &mut TestAppContext| -> Vec<String> {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_selected_paths())
    };
    let shift = gpui_kit::Modifiers {
        shift: true,
        ..NONE
    };
    // A plain click opens the file and starts over; Ctrl adds the cursor row and the clicked one.
    let first = row_of(cx, &ws, "src/a.txt");
    let p = centre(cx, window, &first);
    click_at(cx, window, p, NONE);
    assert!(picked(cx).is_empty() || picked(cx).len() == 1);
    let top = row_of(cx, &ws, "top.txt");
    let p = centre(cx, window, &top);
    click_at(
        cx,
        window,
        p,
        gpui_kit::Modifiers {
            control: true,
            ..NONE
        },
    );
    assert_eq!(
        picked(cx),
        vec!["src/a.txt".to_string(), "top.txt".to_string()]
    );
    // Shift takes the range from the anchor (the Ctrl-clicked row) to the clicked one.
    let doc = row_of(cx, &ws, "doc.pdf");
    let p = centre(cx, window, &doc);
    click_at(cx, window, p, shift);
    let got = picked(cx);
    assert!(got.contains(&"top.txt".to_string()) && got.contains(&"doc.pdf".to_string()));
    assert!(got.len() >= 2);
    // A right click on a row inside the selection acts on all of it: the selection's menu, titled by count.
    right_click_row(cx, window, &top);
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the menu opened");
    let (title, labels) = menu.read_with(cx, |m, _| {
        (m.title().unwrap_or_default().to_string(), m.labels())
    });
    assert_eq!(title, pm::title_files(got.len() as u64));
    for want in [
        sp::FM_IGNORE.get(),
        pm::COPY_PATHS.get(),
        pm::RESTORE_MANY.get(),
    ] {
        assert!(
            labels.iter().any(|l| l == want),
            "`{want}` is a row of the selection menu: {labels:?}"
        );
    }
    press(cx, window, "escape");
    // A right click on a row outside the selection starts over: that file's own menu.
    let other = row_of(cx, &ws, "data.dat");
    right_click_row(cx, window, &other);
    assert!(picked(cx).is_empty());
    let labels = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .unwrap()
        .read_with(cx, |m, _| m.labels());
    assert!(
        !labels.iter().any(|l| l == pm::COPY_PATHS.get()),
        "a single file's menu: {labels:?}"
    );
}

#[gpui_kit::test]
fn the_edit_image_list_marks_the_default_and_ends_with_configure_which_opens_settings(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::image_edit_in;
    gitpoulpi_desktop::open_with::set_discover(fake_apps);
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    // The OS's applications for the type are found in the background first.
    wait_until(cx, "the OS lookup", |_| {
        gitpoulpi_desktop::open_with::lookup("pic.png").is_some()
    });
    right_click_path(cx, window, &ws, "pic.png");
    click_menu_row(cx, window, &ws, image_edit_in::MENU.get());
    wait_until(cx, "the editors' list", |cx| dialog_open(cx, window));
    let spec = cx
        .update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .expect("the list is open")
        .read_with(cx, |q, _| q.spec().clone());
    let labels: Vec<&str> = spec.choices.iter().map(|c| c.label.as_str()).collect();
    // The terminal UI's popup: every editor with the default marked, then `Configure...` last.
    assert!(labels.len() >= 2, "{labels:?}");
    assert_eq!(
        labels.last().copied(),
        Some(format!("  {}", image_edit_in::CONFIGURE.get()).as_str())
    );
    let marked: Vec<&&str> = labels
        .iter()
        .filter(|l| l.starts_with("\u{2022} "))
        .collect();
    assert_eq!(marked.len(), 1, "one default marker in {labels:?}");
    assert!(labels[..labels.len() - 1]
        .iter()
        .all(|l| l.starts_with("\u{2022} ") || l.starts_with("  ")));
    // The applications the OS registers for the type follow the configured editors (the terminal UI's
    // `current_entries_for`), the configured default stays the marked one.
    let viewer = labels.iter().position(|l| l.ends_with(" Viewer"));
    let reader = labels.iter().position(|l| l.ends_with(" Reader"));
    assert!(viewer.is_some() && reader > viewer, "{labels:?}");
    assert!(
        !labels[viewer.unwrap()].starts_with("\u{2022} "),
        "{labels:?}"
    );
    // Picking `Configure...` opens Settings on its Images page.
    answer(cx, window, labels.len() - 1);
    wait_until(cx, "Settings", |cx| {
        cx.update(|cx| gitpoulpi_desktop::settings::current(cx))
            .is_some()
    });
    let view = cx
        .update(|cx| gitpoulpi_desktop::settings::current(cx))
        .unwrap();
    assert_eq!(
        view.read_with(cx, |v, _| v.page()),
        gitpoulpi_app::settings::Page::Images
    );
}

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.read_from_clipboard().and_then(|c| c.text())
}

/// da9260755: a late answer that adds a row above the one aimed at shifts every row below it. A click or an
/// Enter that was aimed at the painted rows must not run the row now at that index: it does nothing until the
/// new rows are painted, then works. A real right click opens the menu; before the repaint the row's own
/// click handler (`activate`) and the real Enter key are used; after it, a real click.
#[gpui_kit::test]
fn a_menu_that_gains_a_row_ignores_one_press_until_the_repaint(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::ref_menu::Item;
    use gitpoulpi_i18n::msg::status_pane as sp;
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    let sel = row_of(cx, &ws, "src/a.txt");
    right_click_row(cx, window, &sel);
    // git's own late answer (the binary row) would replace the rows this test puts in: let it land first.
    wait_until(cx, "git's binary answer", |cx| {
        !rows(cx, &ws)
            .iter()
            .any(|l| l == sp::FM_TREAT_PENDING.get())
    });
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    let copy = rows(cx, &ws)
        .iter()
        .position(|l| l == sp::FA_COPY_PATH.get())
        .expect("a Copy path row");
    // The pointer is aimed at the row after Copy path; a row then appears above everything.
    let aimed = copy + 1;
    let mut items = menu.read_with(cx, |m, _| m.items().to_vec());
    items.insert(
        0,
        Item::Action {
            label: "Edit in...".into(),
            op: None,
            disabled: None,
            danger: false,
            key: None,
        },
    );
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("sentinel".into())));
    // All inside one update, so no frame is painted between the answer and the press.
    cx.update_window(window, |_, w, cx| {
        menu.update(cx, |m, cx| m.replace_items(items, cx));
        // Not painted yet: the click handler and the Enter key do nothing.
        menu.update(cx, |m, cx| m.activate(aimed, cx));
        menu.update(cx, |m, cx| m.select(aimed, cx));
        // What the Enter key calls (a test window repaints before it delivers a key).
        menu.update(cx, |m, cx| m.activate_selected(cx));
        let _ = w;
    })
    .unwrap();
    cx.run_until_parked();
    assert!(menu_open(cx, &ws), "the menu stays");
    assert_eq!(
        clipboard(cx).as_deref(),
        Some("sentinel"),
        "no neighbour ran"
    );
    // After the repaint the same click runs the row that is there now.
    settle(cx, window);
    let p = centre(cx, window, &format!("ref-menu-row-{aimed}"));
    click_at(cx, window, p, NONE);
    assert_eq!(clipboard(cx).as_deref(), Some("src/a.txt"));
}
