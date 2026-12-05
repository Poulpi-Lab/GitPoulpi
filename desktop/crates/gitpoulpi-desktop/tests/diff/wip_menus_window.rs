//! The working-changes lists' menus, driven with real right clicks: a folder row's menu in Tree mode (the
//! terminal UI's `folder_context_entries`, submenus and all), and the "Open with" / "Edit image in" rows of a
//! working-tree file's menu, with "Treat as" waiting for git's binary answer.

use crate::commit_ops_common;
use crate::gesture_common;

use std::sync::Mutex;

use commit_ops_common::{answer, dialog_open, open, wait_until, NONE};
use gesture_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::commands::file_ops;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

type Opened = (AnyWindowHandle, Entity<Workspace>);

const PDF: &[u8] = b"%PDF-1.4\n\0\0\0";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

/// src/a.txt, src/deep/b.txt, doc.pdf and pic.png are committed and then changed in the working tree.
fn dirty() -> FixtureRepo {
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
    std::fs::write(root.join("doc.pdf"), PDF).unwrap();
    std::fs::write(root.join("pic.png"), PNG).unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "add the files"]);
    std::fs::write(root.join("src/a.txt"), "alpha 2\n").unwrap();
    std::fs::write(root.join("src/deep/b.txt"), "beta 2\n").unwrap();
    std::fs::write(root.join("doc.pdf"), b"%PDF-1.4\n\0\0\0 2").unwrap();
    std::fs::write(root.join("pic.png"), b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR2").unwrap();
    repo
}

fn on_changes(cx: &mut TestAppContext, repo: &FixtureRepo) -> Opened {
    on_changes_n(cx, repo, 4)
}

/// The window once the Unstaged list shows `files` files.
fn on_changes_n(cx: &mut TestAppContext, repo: &FixtureRepo, files: usize) -> Opened {
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    let opened = open(cx, repo.root(), dir.path());
    std::mem::forget(dir);
    let ws = opened.1.clone();
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).section_len(StatusSection::Unstaged) == files
                && ws.right.read(cx).shows_working_changes()
        })
    });
    settle(cx, opened.0);
    opened
}

fn row_sel(cx: &mut TestAppContext, ws: &Entity<Workspace>, path: &str) -> String {
    let ix = ws.read_with(cx, |ws, cx| {
        ws.right
            .read(cx)
            .all_row_paths(StatusSection::Unstaged)
            .iter()
            .position(|p| p == path)
            .unwrap_or_else(|| panic!("{path} is not listed"))
    });
    format!("wip-row-ufiles-{ix}")
}

fn rows(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<String> {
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

fn click_menu_row(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    label: &str,
) {
    let all = rows(cx, ws);
    let ix = all
        .iter()
        .position(|l| l == label)
        .unwrap_or_else(|| panic!("no `{label}` row in {all:?}"));
    let p = centre(cx, window, &format!("ref-menu-row-{ix}"));
    click_at(cx, window, p, NONE);
}

fn right_click_path(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    path: &str,
) {
    settle(cx, window);
    let sel = row_sel(cx, ws, path);
    let p = centre(cx, window, &sel);
    right_click_at(cx, window, p);
}

fn tree(cx: &mut TestAppContext, ws: &Entity<Workspace>, window: AnyWindowHandle) {
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| r.set_tree(true, cx))
    });
    settle(cx, window);
}

fn staged(repo: &FixtureRepo) -> Vec<String> {
    repo.git(&["diff", "--cached", "--name-only"])
        .lines()
        .map(str::to_string)
        .collect()
}

#[gpui_kit::test]
fn a_folder_row_of_unstaged_has_the_terminal_uis_menu_and_stage_folder_stages_it(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::{pane_menu as pm, status_pane as sp, tree_fold as tf};
    let repo = dirty();
    let (window, ws) = on_changes(cx, &repo);
    tree(cx, &ws, window);
    right_click_path(cx, window, &ws, "src");
    let got = rows(cx, &ws);
    let want = vec![
        sp::FO_STAGE.get().to_string(),
        sp::FO_DISCARD.get().to_string(),
        sp::fo_ignore_named("src/"),
        sp::FO_TREAT.get().to_string(),
        pm::CONVERT.get().to_string(),
        sp::FO_STASH.get().to_string(),
        sp::FO_CREATE_PATCH.get().to_string(),
        String::new(),
        sp::FO_OPEN.get().to_string(),
        sp::FO_CREATE_FILE.get().to_string(),
        String::new(),
        tf::EXPAND_BELOW.get().to_string(),
        tf::COLLAPSE_BELOW.get().to_string(),
    ];
    assert_eq!(got, want);
    // Discard is red, as every row that stops at a confirmation.
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    // The submenus: Treat has Binary and Text, Convert has its three groups.
    click_menu_row(cx, window, &ws, sp::FO_TREAT.get());
    assert_eq!(
        rows(cx, &ws),
        vec![
            sp::FO_TREAT_BINARY.get().to_string(),
            sp::FO_TREAT_TEXT.get().to_string()
        ]
    );
    menu.update(cx, |m, cx| {
        m.back(cx);
    });
    click_menu_row(cx, window, &ws, pm::CONVERT.get());
    assert_eq!(
        rows(cx, &ws),
        vec![
            pm::CONVERT_ENCODING.get().to_string(),
            pm::CONVERT_EOL.get().to_string(),
            pm::CONVERT_INDENT.get().to_string()
        ]
    );
    menu.update(cx, |m, cx| {
        m.back(cx);
    });
    click_menu_row(cx, window, &ws, sp::FO_STAGE.get());
    wait_until(cx, "the folder staged", |_| {
        staged(&repo) == ["src/a.txt", "src/deep/b.txt"]
    });
}

#[gpui_kit::test]
fn a_staged_folder_unstages_and_has_neither_discard_nor_ignore(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::status_pane as sp;
    let repo = dirty();
    repo.git(&["add", "src"]);
    let (window, ws) = {
        let dir = gitpoulpi_testkit::process_tempdir().unwrap();
        let opened = open(cx, repo.root(), dir.path());
        std::mem::forget(dir);
        opened
    };
    wait_until(cx, "the staged folder", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).section_len(StatusSection::Staged) == 2
        })
    });
    tree(cx, &ws, window);
    let ix = ws.read_with(cx, |ws, cx| {
        ws.right
            .read(cx)
            .all_row_paths(StatusSection::Staged)
            .iter()
            .position(|p| p == "src")
            .unwrap()
    });
    let p = centre(cx, window, &format!("wip-row-sfiles-{ix}"));
    right_click_at(cx, window, p);
    let got = rows(cx, &ws);
    assert_eq!(got[0], sp::FO_UNSTAGE.get());
    assert!(!got.iter().any(|l| l == sp::FO_DISCARD.get()), "{got:?}");
    assert!(
        !got.iter().any(|l| l == &sp::fo_ignore_named("src/")),
        "{got:?}"
    );
    click_menu_row(cx, window, &ws, sp::FO_UNSTAGE.get());
    wait_until(cx, "the folder unstaged", |_| staged(&repo).is_empty());
}

#[gpui_kit::test]
fn discard_in_a_folder_menu_asks_and_ignore_and_create_file_work(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::status_pane as sp;
    let repo = dirty();
    let (window, ws) = on_changes(cx, &repo);
    tree(cx, &ws, window);
    right_click_path(cx, window, &ws, "src");
    click_menu_row(cx, window, &ws, sp::FO_DISCARD.get());
    assert!(dialog_open(cx, window), "Discard asks first");
    answer(cx, window, 1);
    assert_eq!(
        std::fs::read_to_string(repo.root().join("src/a.txt")).unwrap(),
        "alpha 2\n",
        "No keeps the change"
    );
    right_click_path(cx, window, &ws, "src");
    click_menu_row(cx, window, &ws, &sp::fo_ignore_named("src/"));
    wait_until(cx, "the file picker", |cx| dialog_open(cx, window));
    answer(cx, window, 0);
    wait_until(cx, "the rule", |_| {
        std::fs::read_to_string(repo.root().join(".gitignore")).is_ok_and(|t| t.contains("src/"))
    });
    right_click_path(cx, window, &ws, "src");
    click_menu_row(cx, window, &ws, sp::FO_CREATE_FILE.get());
    // The terminal UI asks for the name inline, over the Unstaged list, not in a dialog.
    assert!(
        ws.read_with(cx, |ws, cx| ws.right.read(cx).new_file_open()),
        "Create file asks for the name"
    );
    assert!(!dialog_open(cx, window));
}

#[gpui_kit::test]
fn collapse_below_folds_the_folder_row_and_what_is_under_it(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::tree_fold as tf;
    let repo = dirty();
    let (window, ws) = on_changes(cx, &repo);
    tree(cx, &ws, window);
    let all = |cx: &mut TestAppContext| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).all_row_paths(StatusSection::Unstaged)
        })
    };
    let before = all(cx);
    right_click_path(cx, window, &ws, "src");
    click_menu_row(cx, window, &ws, tf::COLLAPSE_BELOW.get());
    let after = all(cx);
    assert!(after.len() < before.len(), "{before:?} then {after:?}");
    assert!(after.iter().any(|p| p == "src"), "the folder stays");
    settle(cx, window);
    right_click_path(cx, window, &ws, "src");
    click_menu_row(cx, window, &ws, tf::EXPAND_BELOW.get());
    assert_eq!(all(cx), before);
}

// -- Open with / Edit image in -------------------------------------------------------------------------

static SPAWNED: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());

fn fake_apps(_probe: &str) -> gitpoulpi_config::os_apps::Found {
    gitpoulpi_config::os_apps::Found {
        apps: vec![gitpoulpi_config::os_apps::OsApp {
            name: "Viewer".into(),
            command: "viewer ${file}".into(),
            key: "viewer".into(),
            default: true,
        }],
        textual: false,
    }
}

#[gpui_kit::test]
fn the_working_file_menu_has_open_with_and_edit_image_in_between_default_and_show_in_folder(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::{image_edit_in, open_with, status_pane as sp};
    gitpoulpi_desktop::open_with::set_discover(fake_apps);
    file_ops::set_spawner(|argv, _| {
        SPAWNED.lock().unwrap().push(argv.to_vec());
        Ok(())
    });
    let repo = dirty();
    let (window, ws) = on_changes(cx, &repo);
    let between = |got: &[String], row: &str| {
        let at = got.iter().position(|l| l == row).expect(row);
        got[at - 1] == sp::FA_OPEN_IN_DEFAULT.get() && got[at + 1] == sp::FA_SHOW_IN_FOLDER.get()
    };
    right_click_path(cx, window, &ws, "doc.pdf");
    let got = rows(cx, &ws);
    assert!(between(&got, open_with::MENU.get()), "{got:?}");
    assert!(!got.iter().any(|l| l == image_edit_in::MENU.get()));
    // The working-tree file is handed over as it is.
    click_menu_row(cx, window, &ws, open_with::MENU.get());
    wait_until(cx, "the list", |cx| dialog_open(cx, window));
    answer(cx, window, 0);
    wait_until(cx, "the program started", |_| {
        SPAWNED
            .lock()
            .unwrap()
            .iter()
            .any(|a| a.first().map(String::as_str) == Some("viewer"))
    });
    let started = SPAWNED
        .lock()
        .unwrap()
        .iter()
        .find(|a| a[0] == "viewer")
        .cloned()
        .unwrap();
    assert_eq!(
        started[1],
        repo.root().join("doc.pdf").to_string_lossy().as_ref()
    );

    right_click_path(cx, window, &ws, "pic.png");
    let got = rows(cx, &ws);
    assert!(between(&got, image_edit_in::MENU.get()), "{got:?}");
    assert!(!got.iter().any(|l| l == open_with::MENU.get()));
    click_menu_row(cx, window, &ws, image_edit_in::MENU.get());
    wait_until(cx, "the editors", |cx| dialog_open(cx, window));
}

#[gpui_kit::test]
fn the_working_file_menu_waits_for_gits_binary_answer_in_place(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::{pane_menu as pm, status_pane as sp};
    let repo = dirty();
    let (window, ws) = on_changes(cx, &repo);
    right_click_path(cx, window, &ws, "doc.pdf");
    // Placeholder or already answered: the row count never changes, so a click aimed below cannot slip.
    let first = rows(cx, &ws);
    wait_until(cx, "git's answer", |cx| {
        !rows(cx, &ws)
            .iter()
            .any(|l| l == sp::FM_TREAT_PENDING.get())
    });
    let got = rows(cx, &ws);
    assert_eq!(got.len(), first.len(), "{first:?} then {got:?}");
    assert!(got.iter().any(|l| l == sp::FM_TREAT_TEXT.get()), "{got:?}");
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    let convert = got.iter().position(|l| l == pm::CONVERT.get()).unwrap();
    assert_eq!(
        menu.read_with(cx, |m, _| m.refusal(convert)).as_deref(),
        Some(pm::BINARY_FILE.get())
    );
}

/// LFS status ready to offer "Track in LFS" rows: git-lfs installed, nothing tracked yet.
fn lfs_installed() -> gitpoulpi_link::lfs_ui::LfsSnapshot {
    use gitpoulpi_core::domain::{LfsBinary, LfsRepoStatus};
    gitpoulpi_link::lfs_ui::LfsSnapshot {
        status: Some(LfsRepoStatus {
            binary: LfsBinary::Installed {
                version: "3.4.0".into(),
            },
            uses_lfs: false,
            filters_configured: true,
            hooks_installed: true,
            patterns: Vec::new(),
        }),
        files: Vec::new(),
        locks: None,
    }
}

/// LFS status landed after the menu opened, then git's binary answer: the answer swaps in the Treat and
/// Convert rows only, so the late LFS row does not push "Open with..." down. A real click at the place the row
/// was drawn opens the list of programs, not "Open in default program" (the row that moved under it).
#[gpui_kit::test]
fn a_late_binary_answer_after_lfs_status_leaves_open_with_under_the_pointer(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::open_with;
    file_ops::set_spawner(|argv, _| {
        SPAWNED.lock().unwrap().push(argv.to_vec());
        Ok(())
    });
    gitpoulpi_desktop::open_with::set_discover(fake_apps);
    let repo = dirty();
    let (window, ws) = on_changes(cx, &repo);
    // The menu opens before LFS status is known: the opening read lands first, then is forgotten.
    wait_until(cx, "the opening LFS read", |cx| {
        ws.read_with(cx, |ws, _| ws.lfs_view().is_some())
    });
    ws.update(cx, |ws, cx| {
        ws.set_lfs_snapshot(
            gitpoulpi_link::lfs_ui::LfsSnapshot {
                status: None,
                files: Vec::new(),
                locks: None,
            },
            cx,
        )
    });
    right_click_path(cx, window, &ws, "doc.pdf");
    settle(cx, window);
    let before = rows(cx, &ws);
    assert!(!before.iter().any(|l| l == "LFS"), "{before:?}");
    let ix = before
        .iter()
        .position(|l| l == open_with::MENU.get())
        .unwrap_or_else(|| panic!("no Open with row in {before:?}"));
    // Where the pointer is aimed: the row as drawn now.
    let aimed = centre(cx, window, &format!("ref-menu-row-{ix}"));
    let spawned_before = SPAWNED.lock().unwrap().len();
    let rel = std::path::Path::new("doc.pdf");
    // One update: no paint between the LFS status and the answer.
    ws.update(cx, |ws, cx| {
        ws.set_lfs_snapshot(lfs_installed(), cx);
        let root = ws.backend().repo_root();
        gitpoulpi_link::binary_hint::record(&root, rel, true);
        ws.refresh_menu_hint(rel, cx);
    });
    // The next menu would have the LFS row: the state behind the open one did grow.
    assert!(
        ws.read_with(cx, |ws, _| ws
            .lfs_view()
            .is_some_and(|v| !v.file_rows("doc.pdf").is_empty())),
        "LFS rows are due"
    );
    settle(cx, window);
    let after = rows(cx, &ws);
    // The click first: what it runs is the point; the rows explain it below.
    click_at(cx, window, aimed, NONE);
    cx.run_until_parked();
    assert_eq!(
        SPAWNED.lock().unwrap()[spawned_before..],
        [] as [Vec<String>; 0],
        "nothing was opened in the default program ({before:?} then {after:?})"
    );
    wait_until(cx, "the list of programs", |cx| dialog_open(cx, window));
    let title = cx.update(|cx| {
        gitpoulpi_desktop::dialogs::current(cx).map(|d| d.read(cx).spec().title.clone())
    });
    assert_eq!(title.as_deref(), Some(open_with::BUTTON.get()));
    assert_eq!(after.len(), before.len(), "{before:?}\n{after:?}");
    assert_eq!(after[ix], open_with::MENU.get(), "{after:?}");
}

/// "Open with..." while the OS lookup for the type is still running: the list opens at once with one
/// "looking up apps..." row, then fills itself in when the answer lands, and the pick runs.
#[gpui_kit::test]
fn open_with_before_the_lookup_lands_opens_the_list_and_fills_it_in(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::open_with;
    file_ops::set_spawner(|argv, _| {
        SPAWNED.lock().unwrap().push(argv.to_vec());
        Ok(())
    });
    let name = "notes.slowtype";
    gitpoulpi_desktop::open_with::hold(name);
    let repo = dirty();
    std::fs::write(repo.root().join(name), b"\0\x01slow").unwrap();
    let (window, ws) = on_changes_n(cx, &repo, 5);
    right_click_path(cx, window, &ws, name);
    click_menu_row(cx, window, &ws, open_with::MENU.get());
    wait_until(cx, "the list", |cx| dialog_open(cx, window));
    let choices = |cx: &mut TestAppContext| -> Vec<String> {
        cx.update(|cx| {
            gitpoulpi_desktop::dialogs::current(cx)
                .map(|d| {
                    d.read(cx)
                        .spec()
                        .choices
                        .iter()
                        .map(|c| c.label.trim().to_string())
                        .collect()
                })
                .unwrap_or_default()
        })
    };
    assert_eq!(choices(cx), vec![open_with::LOOKING_UP.get().to_string()]);
    // Its own program, so the other tests' "viewer" starts never stand in for this one.
    gitpoulpi_desktop::open_with::release(
        name,
        gitpoulpi_config::os_apps::Found {
            apps: vec![gitpoulpi_config::os_apps::OsApp {
                name: "Slow viewer".into(),
                command: "slowviewer ${file}".into(),
                key: "slowviewer".into(),
                default: true,
            }],
            textual: false,
        },
    );
    wait_until(cx, "the apps", |cx| {
        choices(cx) == vec!["\u{2022} Slow viewer".to_string()]
    });
    answer(cx, window, 0);
    wait_until(cx, "the program started", |_| {
        SPAWNED
            .lock()
            .unwrap()
            .iter()
            .any(|a| a.first().map(String::as_str) == Some("slowviewer") && a[1].ends_with(name))
    });
}
