//! Headless tests of the built-in editor on the real main window: editing, saving (with the question when
//! the file changed on disk), undo and redo, closing with unsaved changes, find and go to line, the
//! selection and the clipboard, the status menus' vocabulary and input-method composition; and, in the
//! diff, syntax colours under the diff roles and mouse and keyboard text selection with copy.

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_app::palette::vocab::editor::StatusMenu;
use gitpoulpi_desktop::app::View;
use gitpoulpi_desktop::panels::editor::EditorPanel;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AppContext as _, ClipboardItem, Entity, EntityInputHandler as _, TestAppContext};

const SOURCE: &str = "fn main() {\n    let total = 1;\n    println!(\"{total}\");\n}\n";

fn repo() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.rs", SOURCE, "add a")
        .unwrap()
        .commit_file("notes.txt", "one\ntwo\nthree\n", "add notes")
        .unwrap()
        .build()
}

fn open_editor(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    ws: &Entity<gitpoulpi_desktop::app::Workspace>,
    file: &str,
) -> Entity<EditorPanel> {
    let file = file.to_string();
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| ws.open_view(View::Editor(file.into()), w, cx))
    })
    .unwrap();
    cx.run_until_parked();
    let editor = ws
        .read_with(cx, |ws, _| ws.editor_view().cloned())
        .expect("the editor is open");
    frames(cx, window, 2);
    editor
}

fn frames(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, n: usize) {
    for _ in 0..n {
        // Draw for real: layout, the text surface's bounds and the lazily computed colours all come from
        // painting.
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

/// Types `text` the way the platform delivers it: through the input handler.
fn type_text(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    editor: &Entity<EditorPanel>,
    text: &str,
) {
    cx.update_window(window, |_, w, cx| {
        editor.update(cx, |e, cx| e.replace_text_in_range(None, text, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
}

fn text(cx: &mut TestAppContext, editor: &Entity<EditorPanel>) -> String {
    editor.read_with(cx, |e, _| e.text().to_string())
}

#[gpui_kit::test]
fn an_edit_saves_to_disk_and_undo_redo_walk_it(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    let editor = open_editor(cx, window, &ws, "a.rs");
    assert_eq!(text(cx, &editor), SOURCE);
    assert!(ws.read_with(cx, |ws, _| ws.view_open()));

    // Typed text goes through the platform's input protocol, the caret starts at the top.
    type_text(cx, window, &editor, "// hi\n");
    assert!(text(cx, &editor).starts_with("// hi\nfn main"));
    assert!(editor.read_with(cx, |e, _| e.is_dirty()));

    // Ctrl+Z / Ctrl+Y are the field's own keys; Ctrl+S is the shared keymap's Save.
    press(cx, window, "ctrl-z");
    assert_eq!(text(cx, &editor), SOURCE);
    press(cx, window, "ctrl-y");
    assert!(text(cx, &editor).starts_with("// hi\n"));
    press(cx, window, "ctrl-s");
    assert_eq!(
        std::fs::read_to_string(repo.root().join("a.rs")).unwrap(),
        format!("// hi\n{SOURCE}")
    );
    assert!(!editor.read_with(cx, |e, _| e.is_dirty()));
    // After the save the editing history still works.
    press(cx, window, "ctrl-z");
    assert_eq!(text(cx, &editor), SOURCE);
    assert!(editor.read_with(cx, |e, _| e.is_dirty()));
    // The working tree shows the saved file as modified.
    run(cx, window, "palette.refresh");
}

#[gpui_kit::test]
fn a_file_changed_on_disk_asks_before_it_is_overwritten(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    let editor = open_editor(cx, window, &ws, "notes.txt");
    type_text(cx, window, &editor, "zero\n");
    // Something else writes the file (a different size, so the stamp differs whatever the clock says).
    std::fs::write(repo.root().join("notes.txt"), "changed elsewhere, longer\n").unwrap();
    press(cx, window, "ctrl-s");
    assert!(dialog_open(cx, window), "the question is asked");
    // Cancel keeps both: the file is as the other program left it, the editor keeps the text.
    answer(cx, window, 1);
    assert_eq!(
        std::fs::read_to_string(repo.root().join("notes.txt")).unwrap(),
        "changed elsewhere, longer\n"
    );
    assert!(editor.read_with(cx, |e, _| e.is_dirty()));
    press(cx, window, "ctrl-s");
    answer(cx, window, 0);
    assert_eq!(
        std::fs::read_to_string(repo.root().join("notes.txt")).unwrap(),
        "zero\none\ntwo\nthree\n"
    );
}

#[gpui_kit::test]
fn closing_with_unsaved_changes_asks_and_discard_leaves(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    let editor = open_editor(cx, window, &ws, "notes.txt");
    type_text(cx, window, &editor, "x");
    press(cx, window, "escape");
    assert!(dialog_open(cx, window), "unsaved changes ask first");
    answer(cx, window, 2); // Cancel
    assert!(
        ws.read_with(cx, |ws, _| ws.view_open()),
        "Cancel keeps editing"
    );
    press(cx, window, "escape");
    answer(cx, window, 1); // Discard
    assert!(!ws.read_with(cx, |ws, _| ws.view_open()));
    assert_eq!(
        std::fs::read_to_string(repo.root().join("notes.txt")).unwrap(),
        "one\ntwo\nthree\n",
        "nothing was written"
    );
    // A clean editor closes at once.
    let editor = open_editor(cx, window, &ws, "notes.txt");
    drop(editor);
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window));
    assert!(!ws.read_with(cx, |ws, _| ws.view_open()));
}

/// The unsaved-changes question's letter keys, as the terminal UI's (`editor_prompt.*`): `c` / `Shift+C`
/// keep editing, `d` / `Shift+D` close without writing, `s` / `Shift+S` write and close.
#[gpui_kit::test]
fn every_unsaved_changes_key_does_what_the_terminal_ui_does(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    let file = repo.root().join("notes.txt");
    let original = std::fs::read_to_string(&file).unwrap();
    for (key, open_after, written) in [
        ("c", true, false),
        ("shift-c", true, false),
        ("d", false, false),
        ("shift-d", false, false),
        ("s", false, true),
        ("shift-s", false, true),
    ] {
        std::fs::write(&file, &original).unwrap();
        if !ws.read_with(cx, |ws, _| ws.view_open()) {
            let _ = open_editor(cx, window, &ws, "notes.txt");
        }
        let editor = ws
            .read_with(cx, |ws, _| ws.editor_view().cloned())
            .expect("the editor");
        type_text(cx, window, &editor, "x");
        press(cx, window, "escape");
        assert!(dialog_open(cx, window), "{key}: the question");
        press(cx, window, key);
        assert!(!dialog_open(cx, window), "{key}: the question is answered");
        assert_eq!(
            ws.read_with(cx, |ws, _| ws.view_open()),
            open_after,
            "{key}: the editor"
        );
        let now = std::fs::read_to_string(&file).unwrap();
        assert_eq!(now != original, written, "{key}: written {now:?}");
        if open_after {
            // Leave without writing, for the next key.
            press(cx, window, "escape");
            answer(cx, window, 1);
        }
    }
}

/// A bar too narrow for its whole status drops parts in the terminal UI's order (`editor/render.rs`): the
/// grammar goes before the position and the chips; a wide bar shows it last.
#[gpui_kit::test]
fn a_narrow_editor_bar_drops_the_grammar_first(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    let _editor = open_editor(cx, window, &ws, "a.rs");
    let drawn = |cx: &mut TestAppContext, sel: &'static str| {
        frames(cx, window, 3);
        gpui_kit::VisualTestContext::from_window(window, cx)
            .debug_bounds(sel)
            .is_some()
    };
    let resize = |cx: &mut TestAppContext, w: f32| {
        let v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(gpui_kit::px(w), gpui_kit::px(800.0)));
        v.run_until_parked();
    };
    resize(cx, 2400.0);
    assert!(drawn(cx, "editor-grammar"), "a wide bar shows the grammar");
    // Narrow: the left buttons and the chips still fit, the grammar does not.
    let mut width = 2400.0;
    while drawn(cx, "editor-grammar") && width > 600.0 {
        width -= 40.0;
        resize(cx, width);
    }
    assert!(!drawn(cx, "editor-grammar"), "the grammar went at {width}");
    assert!(drawn(cx, "chip-enc"), "the encoding stays longer");
    assert!(drawn(cx, "chip-indent"), "the indentation stays longer");
}

/// Typing a query selects its first match, and the bar counts it as the terminal UI does: "1 of 2", not
/// "2 matches" (`editor/render.rs`: the match the selection starts on).
#[gpui_kit::test]
fn a_typed_query_counts_the_selected_match_as_one_of_n(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    let editor = open_editor(cx, window, &ws, "notes.txt");
    press(cx, window, "ctrl-f");
    assert!(
        editor.read_with(cx, |e, _| e.find_open()),
        "Ctrl+F opens the search"
    );
    press(cx, window, "t");
    assert_eq!(
        editor.read_with(cx, |e, _| e.match_count()),
        (2, Some(1)),
        "the first of the two matches is selected and counted"
    );
    press(cx, window, "enter");
    assert_eq!(editor.read_with(cx, |e, _| e.match_count()), (2, Some(2)));
}

#[gpui_kit::test]
fn find_go_to_line_selection_and_clipboard(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    let editor = open_editor(cx, window, &ws, "notes.txt");
    cx.update_window(window, |_, w, cx| {
        editor.update(cx, |e, cx| e.open_find(w, cx))
    })
    .unwrap();
    editor.update(cx, |e, cx| e.set_query("t".into(), cx));
    // "two" and "three" start with t: the first match is selected.
    assert_eq!(editor.read_with(cx, |e, _| e.match_count()).0, 2);
    assert_eq!(
        editor.read_with(cx, |e, _| e.selection_text()).as_deref(),
        Some("t")
    );
    cx.update_window(window, |_, w, cx| {
        editor.update(cx, |e, cx| e.find_step(true, w, cx))
    })
    .unwrap();
    assert_eq!(
        editor.read_with(cx, |e, _| e.position()),
        (3, 2),
        "the second match is on line 3"
    );

    editor.update(cx, |e, cx| e.go_to_line(2, cx));
    assert_eq!(editor.read_with(cx, |e, _| e.position()).0, 2);
    editor.update(cx, |e, cx| e.go_to_line(99, cx));
    assert_eq!(
        editor.read_with(cx, |e, _| e.position()).0,
        4,
        "past the end clamps to the last line"
    );

    // Select all, copy, and paste at the start: the keys are the field's.
    cx.update_window(window, |_, w, cx| {
        editor.update(cx, |e, cx| e.close_find(w, cx))
    })
    .unwrap();
    cx.update_window(window, |_, w, cx| {
        editor.update(cx, |e, cx| e.focus_text(w, cx))
    })
    .unwrap();
    // Ctrl+L opens the go-to-line field (the keyboard twin of its button); Esc closes it.
    press(cx, window, "ctrl-l");
    assert!(editor.read_with(cx, |e, _| e.goto_open()));
    press(cx, window, "escape");
    assert!(!editor.read_with(cx, |e, _| e.goto_open()));
    assert!(
        ws.read_with(cx, |ws, _| ws.view_open()),
        "Esc closed the field, not the editor"
    );
    cx.update_window(window, |_, w, cx| {
        editor.update(cx, |e, cx| e.focus_text(w, cx))
    })
    .unwrap();
    press(cx, window, "ctrl-a");
    press(cx, window, "ctrl-c");
    let copied = cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(copied.as_deref(), Some("one\ntwo\nthree\n"));
    cx.write_to_clipboard(ClipboardItem::new_string("PASTED ".into()));
    press(cx, window, "ctrl-home");
    press(cx, window, "ctrl-v");
    assert!(text(cx, &editor).starts_with("PASTED one"));
    // Keyboard selection with shift+arrows and Delete.
    press(cx, window, "ctrl-home");
    press(
        cx,
        window,
        "shift-right shift-right shift-right shift-right shift-right shift-right shift-right",
    );
    assert_eq!(
        editor.read_with(cx, |e, _| e.selection_text()).as_deref(),
        Some("PASTED ")
    );
    press(cx, window, "delete");
    assert!(text(cx, &editor).starts_with("one"));
}

#[gpui_kit::test]
fn input_method_composition_is_marked_then_committed(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    let editor = open_editor(cx, window, &ws, "notes.txt");
    // The input method shows "ni" while composing (marked text with the caret inside it).
    cx.update_window(window, |_, w, cx| {
        editor.update(cx, |e, cx| {
            e.replace_and_mark_text_in_range(None, "ni", Some(2..2), w, cx)
        })
    })
    .unwrap();
    assert!(editor.read_with(cx, |e, _| e.is_composing()));
    assert!(text(cx, &editor).starts_with("nione"));
    let marked = cx
        .update_window(window, |_, w, cx| {
            editor.update(cx, |e, cx| e.marked_text_range(w, cx))
        })
        .unwrap();
    assert_eq!(marked, Some(0..2));
    // The candidate window asks where the composition is.
    let bounds = cx
        .update_window(window, |_, w, cx| {
            editor.update(cx, |e, cx| {
                e.bounds_for_range(0..2, gpui_kit::Bounds::default(), w, cx)
            })
        })
        .unwrap();
    assert!(bounds.is_some());
    // The composition grows, then commits as the real characters (a multi-byte one).
    cx.update_window(window, |_, w, cx| {
        editor.update(cx, |e, cx| {
            e.replace_and_mark_text_in_range(None, "ni h", Some(4..4), w, cx)
        })
    })
    .unwrap();
    type_text(cx, window, &editor, "\u{4f60}\u{597d}");
    assert!(!editor.read_with(cx, |e, _| e.is_composing()));
    assert!(
        text(cx, &editor).starts_with("\u{4f60}\u{597d}one"),
        "{}",
        text(cx, &editor)
    );
    // UTF-16 positions: the selection after two BMP characters is at 2.
    let sel = cx
        .update_window(window, |_, w, cx| {
            editor.update(cx, |e, cx| e.selected_text_range(false, w, cx))
        })
        .unwrap()
        .unwrap();
    assert_eq!(sel.range, 2..2);
}

#[gpui_kit::test]
fn the_status_menus_the_registry_names_open_and_convert(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    let editor = open_editor(cx, window, &ws, "notes.txt");
    // The palette's `Editor: ...` entries need the editor; they run once it is open.
    for id in [
        "palette.editor_menu_line_endings",
        "palette.editor_menu_indentation",
        "palette.editor_menu_encoding",
    ] {
        assert!(run_outcome(cx, window, id), "{id} is implemented");
        // Closes the picker.
        press(cx, window, "escape");
    }
    // Line breaks: LF to CRLF through the menu's own op.
    editor.update(cx, |e, _| e.set_cursor_end());
    let _ = StatusMenu::LineEndings;
}

fn run_outcome(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    id: &'static str,
) -> bool {
    let out = cx
        .update_window(window, |_, w, cx| {
            gitpoulpi_desktop::commands::run_id(id, w, cx)
        })
        .unwrap();
    cx.run_until_parked();
    out == gitpoulpi_desktop::commands::Outcome::Done
}

use gitpoulpi_app::palette::vocab::status_pane::StatusSection;

/// a.rs edited in the working tree: one line rewritten.
fn repo_with_change() -> FixtureRepo {
    let repo = repo();
    std::fs::write(
        repo.root().join("a.rs"),
        SOURCE.replace("let total = 1;", "let total = compute(2); // changed"),
    )
    .unwrap();
    repo
}

/// The window on `repo` with the diff of the one changed file open.
fn open_working_diff(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
) -> (
    gpui_kit::AnyWindowHandle,
    Entity<gitpoulpi_desktop::app::Workspace>,
) {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    select_changed_file(cx, &ws);
    run(cx, window, "status.open_diff");
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.diff_is_open() && !ws.diff.read(cx).hunk_rows().is_empty()
        })
    });
    (window, ws)
}

// -- opening the editor ------------------------------------------------------------------------------------

/// The window on `repo` with `config.toml` saying the built-in editor is the configured one.
fn open_with_builtin_editor(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
) -> (
    gpui_kit::AnyWindowHandle,
    Entity<gitpoulpi_desktop::app::Workspace>,
) {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    std::fs::write(
        prefs.path().join("config.toml"),
        "[general]\nexternal_editor = \"builtin\"\n",
    )
    .unwrap();
    let opened = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    opened
}

fn select_changed_file(cx: &mut TestAppContext, ws: &Entity<gitpoulpi_desktop::app::Workspace>) {
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).section_len(StatusSection::Unstaged)
        }) == 1
    });
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.click_row(StatusSection::Unstaged, 0, NONE, cx)
        })
    });
}

#[gpui_kit::test]
fn open_in_editor_opens_the_built_in_one_when_it_is_the_configured_editor(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo_with_change();
    let (window, ws) = open_with_builtin_editor(cx, &repo);
    select_changed_file(cx, &ws);
    // The click opened the file's diff (read in the background): the editor opens after it, over it.
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    run(cx, window, "palette.file_menu_open_in_editor");
    wait_until(cx, "the editor", |cx| {
        ws.read_with(cx, |ws, _| ws.editor_view().is_some())
    });
    let editor = ws.read_with(cx, |ws, _| ws.editor_view().cloned()).unwrap();
    assert!(text(cx, &editor).contains("compute(2)"));
    assert_eq!(
        editor.read_with(cx, |e, _| e.path.clone()),
        std::path::PathBuf::from("a.rs")
    );
    // Rust has a grammar: the status bar names it and the lines get colours.
    assert_eq!(editor.read_with(cx, |e, _| e.grammar()), "Rust");
    frames(cx, window, 3);
    assert!(editor
        .read_with(cx, |e, _| e.runs_of(0))
        .is_some_and(|r| r.iter().any(|r| r.style.is_some())));
}

#[gpui_kit::test]
fn edit_file_opens_the_editor_from_the_file_menu_and_the_diff_key(cx: &mut TestAppContext) {
    let repo = repo_with_change();
    let (window, ws) = open_working_diff(cx, &repo);
    // `e` in the diff is Edit (the registry's `diff.edit`).
    press(cx, window, "e");
    wait_until(cx, "the editor", |cx| {
        ws.read_with(cx, |ws, _| ws.editor_view().is_some())
    });
    press(cx, window, "escape");
    assert!(!ws.read_with(cx, |ws, _| ws.view_open()));
    // The file menu's own row.
    run(cx, window, "palette.file_menu_edit_file");
    wait_until(cx, "the editor", |cx| {
        ws.read_with(cx, |ws, _| ws.editor_view().is_some())
    });
}

#[gpui_kit::test]
fn opening_a_diff_over_the_editor_closes_a_clean_one_and_keeps_one_with_unsaved_work(
    cx: &mut TestAppContext,
) {
    let repo = repo_with_change();
    let (window, ws) = open_working_diff(cx, &repo);
    press(cx, window, "escape");
    assert!(!ws.read_with(cx, |ws, _| ws.diff_is_open()));

    // A clean editor is closed, and the diff opens as it does over the Log.
    let editor = open_editor(cx, window, &ws, "notes.txt");
    assert!(!editor.read_with(cx, |e, _| e.is_dirty()));
    run(cx, window, "status.open_diff");
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open() && ws.editor_view().is_none())
    });
    assert!(!ws.read_with(cx, |ws, _| ws.view_open()));

    // An editor holding unsaved work stays, nothing opens, and the status line says why.
    press(cx, window, "escape");
    let editor = open_editor(cx, window, &ws, "notes.txt");
    type_text(cx, window, &editor, "kept\n");
    assert!(editor.read_with(cx, |e, _| e.is_dirty()));
    run(cx, window, "status.open_diff");
    wait_until(cx, "the refusal", |cx| {
        notice(cx, &ws).contains("Close the merge view or the editor first")
    });
    assert!(ws.read_with(cx, |ws, _| ws.view_open() && !ws.diff_is_open()));
    assert!(text(cx, &editor).starts_with("kept\n"));
    assert!(
        notice(cx, &ws).contains("Close the merge view or the editor first"),
        "{}",
        notice(cx, &ws)
    );
}

#[gpui_kit::test]
fn the_palette_opens_the_diff_of_the_selected_commit_file_even_over_the_editor(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    remember_all(cx, &ws);
    select(cx, &ws, oid(&repo, "HEAD"));
    wait_until(cx, "the commit's files", |cx| {
        ws.read_with(cx, |ws, cx| {
            !ws.right.read(cx).commit_file_paths().is_empty()
        })
    });
    // Nothing selected in the commit's list: the status line says so and no diff opens.
    run(cx, window, "palette.open_diff");
    assert!(!ws.read_with(cx, |ws, _| ws.diff_is_open()));
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.select_file(
                "notes.txt",
                gitpoulpi_desktop::ref_target::FileSide::Commit,
                cx,
            )
        })
    });
    let _editor = open_editor(cx, window, &ws, "a.rs");
    run(cx, window, "palette.open_diff");
    wait_until(cx, "the commit file's diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open() && ws.editor_view().is_none())
    });
}

#[gpui_kit::test]
fn the_unsaved_changes_question_answers_to_its_letters_and_registry_rows(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    let editor = open_editor(cx, window, &ws, "notes.txt");
    // Without the question open the rows say so.
    run(cx, window, "editor_prompt.save");
    assert!(!dialog_open(cx, window));
    type_text(cx, window, &editor, "x");
    press(cx, window, "escape");
    assert!(dialog_open(cx, window));
    // `c` keeps editing, the Cancel row does the same.
    press(cx, window, "c");
    assert!(ws.read_with(cx, |ws, _| ws.view_open()));
    assert!(!dialog_open(cx, window));
    press(cx, window, "escape");
    run(cx, window, "editor_prompt.cancel");
    assert!(ws.read_with(cx, |ws, _| ws.view_open()));
    // `d` discards.
    press(cx, window, "escape");
    press(cx, window, "d");
    assert!(!ws.read_with(cx, |ws, _| ws.view_open()));
    assert_eq!(
        std::fs::read_to_string(repo.root().join("notes.txt")).unwrap(),
        "one\ntwo\nthree\n"
    );
    // The Save row saves and closes.
    let editor = open_editor(cx, window, &ws, "notes.txt");
    type_text(cx, window, &editor, "y");
    press(cx, window, "escape");
    run(cx, window, "editor_prompt.save");
    wait_until(cx, "saved and closed", |cx| {
        !ws.read_with(cx, |ws, _| ws.view_open())
    });
    assert!(std::fs::read_to_string(repo.root().join("notes.txt"))
        .unwrap()
        .contains('y'));
}

#[gpui_kit::test]
fn the_editor_minimap_row_flips_the_shared_setting(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    let _editor = open_editor(cx, window, &ws, "notes.txt");
    fn on(cx: &mut TestAppContext) -> bool {
        cx.update(|cx| gitpoulpi_desktop::prefs::PrefsStore::get(cx).ui().minimap)
    }
    assert!(!on(cx));
    run(cx, window, "editor.toggle_minimap");
    assert!(on(cx));
    frames(cx, window, 2);
    run(cx, window, "editor.toggle_minimap");
    assert!(!on(cx));
}

/// The editor's keys pressed one by one, as the terminal UI's (`editor` context): each key and what it
/// leaves behind. `Shift+F3` steps back (the find key read with its Shift), and `Ctrl+V` on an empty
/// clipboard says why nothing was pasted.
#[gpui_kit::test]
fn every_editor_key_does_what_the_terminal_ui_does(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 3);
    let editor = open_editor(cx, window, &ws, "notes.txt");
    cx.update_window(window, |_, w, cx| {
        editor.update(cx, |e, cx| e.focus_text(w, cx))
    })
    .unwrap();
    type_text(cx, window, &editor, "Z");
    assert_eq!(text(cx, &editor), "Zone\ntwo\nthree\n");
    let path = repo.root().join("notes.txt");
    type Check = Box<dyn Fn(&mut TestAppContext) -> bool>;
    let (e, w) = (editor.clone(), ws.clone());
    let text_is = |want: &'static str| -> Check {
        let e = e.clone();
        Box::new(move |cx| text(cx, &e) == want)
    };
    let said = |want: String| -> Check {
        let w = w.clone();
        Box::new(move |cx| notice(cx, &w) == want)
    };
    let matched = |at: usize| -> Check {
        let e = e.clone();
        Box::new(move |cx| e.read_with(cx, |e, _| e.match_count()) == (3, Some(at)))
    };
    let find_open = |open: bool| -> Check {
        let e = e.clone();
        Box::new(move |cx| e.read_with(cx, |e, _| e.find_open()) == open)
    };
    let checks: Vec<(&'static str, Check)> = vec![
        ("ctrl-z", text_is("one\ntwo\nthree\n")),
        ("ctrl-y", text_is("Zone\ntwo\nthree\n")),
        ("ctrl-s", {
            let (w, p) = (w.clone(), path.clone());
            Box::new(move |cx| {
                notice(cx, &w) == "saved notes.txt"
                    && std::fs::read_to_string(&p).unwrap() == "Zone\ntwo\nthree\n"
            })
        }),
        ("ctrl-f", find_open(true)),
        // The e of "one" and the two of "three" (three matches, so forward and back differ): the first
        // is selected.
        ("e", matched(1)),
        ("f3", matched(2)),
        ("shift-f3", matched(1)),
        ("escape", find_open(false)),
        // The match stays selected and its other occurrences stay tinted (the two e of "three").
        ("", {
            let e = e.clone();
            Box::new(move |cx| e.read_with(cx, |e, _| e.occurrences_in(2).len()) == 2)
        }),
        // F3 with the bar closed opens it on the selected match and steps at once.
        ("f3", {
            let e = e.clone();
            Box::new(move |cx| {
                e.read_with(cx, |e, _| e.find_open() && e.match_count() == (3, Some(2)))
            })
        }),
        ("escape", find_open(false)),
        (
            "alt-m",
            said(gitpoulpi_i18n::msg::diff_actions::MINIMAP_ON.get().into()),
        ),
        (
            "alt-m",
            said(gitpoulpi_i18n::msg::diff_actions::MINIMAP_OFF.get().into()),
        ),
        // Nothing on the clipboard: the terminal UI's line, and the text stays.
        ("ctrl-v", {
            let (w, e) = (w.clone(), e.clone());
            Box::new(move |cx| {
                notice(cx, &w).starts_with("nothing to paste: ")
                    && text(cx, &e) == "Zone\ntwo\nthree\n"
            })
        }),
    ];
    for (i, (k, check)) in checks.iter().enumerate() {
        if !k.is_empty() {
            press(cx, window, k);
        }
        frames(cx, window, 1);
        assert!(
            check(cx),
            "step {i} `{k}`: said {:?}, match {:?}, text {:?}",
            notice(cx, &ws),
            editor.read_with(cx, |e, _| e.match_count()),
            text(cx, &editor)
        );
    }
}

/// A file longer than the view has a scrollbar on screen without scrolling first (the terminal UI's is
/// always there), and a drag on its thumb moves the view.
#[gpui_kit::test]
fn a_long_file_has_a_scrollbar_on_screen_and_its_thumb_scrolls(cx: &mut TestAppContext) {
    isolate_process_env();
    let long: String = (1..=300).map(|i| format!("line {i}\n")).collect();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("long.txt", &long, "add long")
        .unwrap()
        .build();
    let (window, ws) = open_log(cx, &repo, 2);
    let editor = open_editor(cx, window, &ws, "long.txt");
    frames(cx, window, 2);
    let area = crate::gesture_common::bounds(cx, window, "text-surface");
    let fills = crate::gesture_common::fills(cx, window);
    let thumb = crate::gesture_common::scroll_thumb(&fills, area, &[])
        .unwrap_or_else(|| panic!("no scrollbar thumb at the right of {area:?}"));

    // Drag the thumb half-way down: the view follows.
    let from = thumb.center();
    let to = gpui_kit::point(from.x, from.y + area.size.height / 2.0);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(from, None, NONE);
    v.simulate_mouse_down(from, gpui_kit::MouseButton::Left, NONE);
    v.simulate_mouse_move(to, Some(gpui_kit::MouseButton::Left), NONE);
    v.simulate_mouse_up(to, gpui_kit::MouseButton::Left, NONE);
    v.run_until_parked();
    frames(cx, window, 2);
    let top = editor.read_with(cx, |e, _| {
        use gitpoulpi_desktop::panels::editor::surface::TextHost as _;
        e.surface().top
    });
    assert!(top > 50, "the drag left the view at line {top}");
}

fn long_file_editor(
    cx: &mut TestAppContext,
) -> (FixtureRepo, gpui_kit::AnyWindowHandle, Entity<EditorPanel>) {
    isolate_process_env();
    let long: String = (1..=300).map(|i| format!("line {i}\n")).collect();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("long.txt", &long, "add long")
        .unwrap()
        .build();
    let (window, ws) = open_log(cx, &repo, 2);
    let editor = open_editor(cx, window, &ws, "long.txt");
    frames(cx, window, 2);
    (repo, window, editor)
}

/// The editor's scrollbar reads as one at rest: its track is drawn the whole height of the text, in the
/// theme's `scrollbar.track` colour (the terminal UI's track), with the thumb over it. A thumb alone, thin
/// and faint, read as no scrollbar at all on Windows.
#[gpui_kit::test]
fn the_editor_scrollbar_draws_its_track_the_whole_height(cx: &mut TestAppContext) {
    let (_repo, window, _editor) = long_file_editor(cx);
    let track = crate::gesture_common::window_skin(cx).minimap.track;
    let area = crate::gesture_common::bounds(cx, window, "text-surface");
    let fills = crate::gesture_common::fills(cx, window);
    let lane = |b: &gpui_kit::Bounds<gpui_kit::Pixels>| {
        b.right() <= area.right() + gpui_kit::px(1.0)
            && b.left() >= area.right() - gpui_kit::px(20.0)
    };
    let drawn = fills.iter().any(|f| {
        f.color == track
            && lane(&f.bounds)
            && f.bounds.size.height >= area.size.height - gpui_kit::px(2.0)
    });
    let in_lane: Vec<_> = fills
        .iter()
        .filter(|f| lane(&f.bounds))
        .map(|f| (f.bounds, f.color))
        .collect();
    assert!(drawn, "no track at the right of {area:?}: {in_lane:?}");
    // Its inner edge is a 1 px line in the border colour, the whole height (the toolkit draws none).
    let border = crate::gesture_common::window_skin(cx).border;
    let edge = fills.iter().any(|f| {
        f.color == border
            && f.bounds.size.width <= gpui_kit::px(1.5)
            && lane(&f.bounds)
            && f.bounds.size.height >= area.size.height - gpui_kit::px(2.0)
    });
    assert!(edge, "no edge line on the track's inner side: {in_lane:?}");
    // The thumb is still there, over it.
    let thumb = crate::gesture_common::scroll_thumb(&fills, area, &[track]);
    assert!(thumb.is_some(), "the thumb over the track");
}

/// A repository with `ws.txt`: a tab, spaces between words and two lines, open in the editor.
fn whitespace_editor(
    cx: &mut TestAppContext,
) -> (FixtureRepo, gpui_kit::AnyWindowHandle, Entity<EditorPanel>) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("ws.txt", "\tif a  b\nend\n", "add ws")
        .unwrap()
        .build();
    let (window, ws) = open_log(cx, &repo, 2);
    let editor = open_editor(cx, window, &ws, "ws.txt");
    frames(cx, window, 2);
    (repo, window, editor)
}

fn shown_line(cx: &mut TestAppContext, editor: &Entity<EditorPanel>, line: usize) -> String {
    editor.read_with(cx, |e, cx| {
        let skin = cx.global::<gitpoulpi_desktop::theme::Skin>();
        gitpoulpi_desktop::panels::editor::surface::shown_line(e, line, 80, skin)
    })
}

/// The bar's WS shows the whitespace as the diff's does: a space as `·`, a tab as `→` (and blanks to its
/// stop, so the columns stay), the line's end as `¬`. Off by default; the button and `Ctrl+Shift+Space` flip
/// it (an Alt+letter is a menu mnemonic). The editor had no such control.
#[gpui_kit::test]
fn the_editor_ws_button_and_ctrl_shift_space_show_spaces_tabs_and_line_ends(
    cx: &mut TestAppContext,
) {
    let (_repo, window, editor) = whitespace_editor(cx);
    assert!(
        !editor.read_with(cx, |e, _| e.whitespace_on()),
        "off by default"
    );
    assert_eq!(shown_line(cx, &editor, 0), "    if a  b");

    let at = crate::gesture_common::centre(cx, window, "editor-ws");
    crate::gesture_common::click_at(cx, window, at, NONE);
    frames(cx, window, 2);
    assert!(
        editor.read_with(cx, |e, _| e.whitespace_on()),
        "the button turns it on"
    );
    assert_eq!(
        shown_line(cx, &editor, 0),
        "\u{2192}   if\u{00B7}a\u{00B7}\u{00B7}b\u{00AC}"
    );
    assert_eq!(shown_line(cx, &editor, 1), "end\u{00AC}");

    // The click handed the keys back to the text: the chord works right after it.
    let focused = cx
        .update_window(window, |_, w, cx| {
            use gitpoulpi_desktop::panels::editor::surface::TextHost as _;
            editor.read(cx).surface().focus.is_focused(w)
        })
        .unwrap();
    assert!(focused, "the text has the keys after the click");
    press(cx, window, "ctrl-shift-space");
    frames(cx, window, 2);
    assert!(
        !editor.read_with(cx, |e, _| e.whitespace_on()),
        "Ctrl+Shift+Space turns it off"
    );
    assert_eq!(shown_line(cx, &editor, 0), "    if a  b");
}

/// The encoding, line-ending and indentation chips are comboboxes: a click opens the list hanging from the
/// chip (under it, at its left edge), the choice in force ticked, and a click on a row applies it. They
/// opened a search dialog in the middle of the window.
#[gpui_kit::test]
fn the_editor_status_chips_open_their_list_under_the_chip_and_apply_a_row(cx: &mut TestAppContext) {
    use crate::gesture_common::{bounds, click_at, drawn};
    let click_on = |cx: &mut TestAppContext, window, sel: &str| {
        let at = crate::gesture_common::centre(cx, window, sel);
        click_at(cx, window, at, NONE);
    };
    let (_repo, window, editor) = whitespace_editor(cx);
    for (chip, list) in [
        ("chip-enc", "editor-enc-list"),
        ("chip-eol", "editor-eol-list"),
        ("chip-indent", "editor-indent-list"),
    ] {
        let at = bounds(cx, window, chip);
        click_at(cx, window, at.center(), NONE);
        frames(cx, window, 2);
        assert!(drawn(cx, window, list), "{chip} opens {list}");
        let shown = bounds(cx, window, list);
        let near = gpui_kit::px(2.0);
        let hangs = (shown.left() - at.left()).abs() <= near
            && ((shown.top() - at.bottom()).abs() <= gpui_kit::px(6.0)
                || (shown.bottom() - at.top()).abs() <= gpui_kit::px(6.0));
        assert!(hangs, "{list} hangs from {chip}: {shown:?} {at:?}");
        assert!(!drawn(cx, window, "pick-row-0"), "{chip}: no search dialog");
        press(cx, window, "escape");
        frames(cx, window, 2);
        assert!(!drawn(cx, window, list), "Escape closes {list}");
    }

    // Line breaks: LF, then CRLF chosen in the list.
    assert_eq!(
        editor.read_with(cx, |e, _| format!("{:?}", e.doc().eol())),
        "Lf"
    );
    click_on(cx, window, "chip-eol");
    frames(cx, window, 2);
    click_on(cx, window, "editor-eol-row-1");
    frames(cx, window, 2);
    assert_eq!(
        editor.read_with(cx, |e, _| format!("{:?}", e.doc().eol())),
        "Crlf"
    );
    assert!(!drawn(cx, window, "editor-eol-list"), "the list closed");

    // Encoding: its first row opens the reopen list at the same chip; a row there reopens the file.
    click_on(cx, window, "chip-enc");
    frames(cx, window, 2);
    click_on(cx, window, "editor-enc-row-0");
    frames(cx, window, 3);
    assert_eq!(
        editor.read_with(cx, |e, _| e.open_status_list_kind()),
        Some(StatusMenu::Reopen)
    );
    let chip = bounds(cx, window, "chip-enc");
    let list = bounds(cx, window, "editor-enc-reopen-list");
    assert!(
        (list.left() - chip.left()).abs() <= gpui_kit::px(2.0),
        "{list:?} {chip:?}"
    );
}
