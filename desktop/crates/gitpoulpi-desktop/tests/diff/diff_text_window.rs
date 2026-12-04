//! Headless tests of the diff's syntax colours and text selection on the real main window: the colours sit
//! under the diff roles (added, removed) and stay readable in a dark and a light theme, plain text gets
//! none, and the mouse (press, drag, release) and the keyboard (`y`, Copy Line, Copy Hunk) select and copy
//! text.

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AppContext as _, Entity, TestAppContext};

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

fn frames(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, n: usize) {
    for _ in 0..n {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::panels::diff::{CopyWhat, DiffPane};
use gitpoulpi_desktop::theme::{self, syntax};
use gpui_kit::{Hsla, Modifiers, MouseButton, VisualTestContext};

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

/// Opens the window on a repository with a working change and its diff of `a.rs` (Inline layout).
fn open_working_diff(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
) -> (
    gpui_kit::AnyWindowHandle,
    Entity<gitpoulpi_desktop::app::Workspace>,
    Entity<DiffPane>,
) {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    gitpoulpi_config::DesktopConfig::set_in_file(
        &gitpoulpi_config::ConfigPaths::for_dir(prefs.path()),
        "ui.diff_layout",
        "inline",
    )
    .unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).section_len(StatusSection::Unstaged)
        }) == 1
            && ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_working_changes())
    });
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.click_row(StatusSection::Unstaged, 0, NONE, cx)
        })
    });
    run(cx, window, "status.open_diff");
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.diff_is_open() && !ws.diff.read(cx).hunk_rows().is_empty()
        })
    });
    let pane = ws.read_with(cx, |ws, _| ws.diff.clone());
    frames(cx, window, 3);
    (window, ws, pane)
}

/// The row of the added line (the one with `compute`).
fn added_row(cx: &mut TestAppContext, pane: &Entity<DiffPane>) -> usize {
    (0..pane.read_with(cx, |p, _| p.row_count()))
        .find(|&r| {
            pane.read_with(cx, |p, cx| {
                p.row_pieces(r, 0, cx)
                    .iter()
                    .map(|(t, ..)| t.as_str())
                    .collect::<String>()
                    .contains("compute")
            })
        })
        .expect("the added line is a row")
}

fn pieces(
    cx: &mut TestAppContext,
    pane: &Entity<DiffPane>,
    row: usize,
) -> Vec<(String, Hsla, Hsla)> {
    pane.read_with(cx, |p, cx| p.row_pieces(row, 0, cx))
}

/// Asks until the lazily computed colours have arrived (each ask advances them).
fn coloured(
    cx: &mut TestAppContext,
    pane: &Entity<DiffPane>,
    row: usize,
) -> Vec<(String, Hsla, Hsla)> {
    let mut last = Vec::new();
    for _ in 0..200 {
        last = pieces(cx, pane, row);
        let colours: std::collections::BTreeSet<String> = last
            .iter()
            .skip(1)
            .map(|(_, fg, _)| format!("{fg:?}"))
            .collect();
        if colours.len() >= 3 {
            return last;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    last
}

#[gpui_kit::test]
fn syntax_colours_sit_under_the_diff_roles_and_stay_readable_in_light_and_dark(
    cx: &mut TestAppContext,
) {
    let repo = repo_with_change();
    let (window, _ws, pane) = open_working_diff(cx, &repo);
    let row = added_row(cx, &pane);
    for want_light in [false, true] {
        let spec = theme::all_presets()
            .into_iter()
            .find(|t| t.light == want_light)
            .expect("a preset of each kind");
        cx.update(|cx| theme::apply(&spec, cx));
        frames(cx, window, 2);
        let line = coloured(cx, &pane, row);
        let text: String = line.iter().map(|(t, ..)| t.as_str()).collect();
        assert!(
            text.starts_with('+') && text.contains("compute(2)"),
            "{text}"
        );
        // Keywords, identifiers, numbers and comments have colours of their own over the role tint.
        let distinct: std::collections::BTreeSet<String> = line
            .iter()
            .skip(1)
            .map(|(_, fg, _)| format!("{fg:?}"))
            .collect();
        assert!(distinct.len() >= 3, "light={want_light}: {line:?}");
        // The row carries the added-line tint, and every piece stays readable on what it sits on.
        for (piece, fg, behind) in line.iter().skip(1) {
            assert!(
                syntax::contrast(*fg, *behind) >= syntax::MIN_CONTRAST - 0.05,
                "light={want_light}: {piece:?} {fg:?} on {behind:?}"
            );
        }
        let skin_bg = cx.update(|cx| cx.global::<theme::Skin>().bg);
        assert_ne!(line[1].2, skin_bg, "the row keeps the added-line tint");
    }
    // The removed line keeps its own role colours under the syntax colours.
    let removed = (0..pane.read_with(cx, |p, _| p.row_count()))
        .find(|&r| {
            pieces(cx, &pane, r)
                .iter()
                .map(|(t, ..)| t.as_str())
                .collect::<String>()
                .starts_with("-    let total")
        })
        .expect("the removed line");
    let line = coloured(cx, &pane, removed);
    assert!(line.skip_first_distinct() >= 2, "{line:?}");
}

trait Distinct {
    fn skip_first_distinct(&self) -> usize;
}

impl Distinct for Vec<(String, Hsla, Hsla)> {
    fn skip_first_distinct(&self) -> usize {
        self.iter()
            .skip(1)
            .map(|(_, fg, _)| format!("{fg:?}"))
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    }
}

#[gpui_kit::test]
fn a_plain_text_diff_has_no_syntax_colours(cx: &mut TestAppContext) {
    let repo = repo();
    std::fs::write(repo.root().join("notes.txt"), "one\nTWO\nthree\n").unwrap();
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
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
    run(cx, window, "status.open_diff");
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.diff_is_open() && !ws.diff.read(cx).hunk_rows().is_empty()
        })
    });
    let pane = ws.read_with(cx, |ws, _| ws.diff.clone());
    frames(cx, window, 3);
    let added = (0..pane.read_with(cx, |p, _| p.row_count()))
        .find(|&r| pieces(cx, &pane, r).iter().any(|(t, ..)| t.contains("TWO")))
        .expect("the added line");
    let line = pieces(cx, &pane, added);
    let colours: std::collections::BTreeSet<String> =
        line.iter().map(|(_, fg, _)| format!("{fg:?}")).collect();
    assert_eq!(colours.len(), 1, "one role colour: {line:?}");
}

#[gpui_kit::test]
fn the_mouse_selects_text_in_the_diff_and_the_keyboard_copies(cx: &mut TestAppContext) {
    let repo = repo_with_change();
    let (window, ws, pane) = open_working_diff(cx, &repo);
    let row = added_row(cx, &pane);
    let code = pane.read_with(cx, |p, cx| {
        p.row_pieces(row, 0, cx)
            .iter()
            .skip(1)
            .map(|(t, ..)| t.clone())
            .collect::<String>()
    });
    assert_eq!(code, "    let total = compute(2); // changed");
    // Press at column 4 ("let"), drag to column 9, release: "let t" is selected.
    let (from, to) = pane.read_with(cx, |p, _| {
        (
            p.text_point(row, 4, 0).unwrap(),
            p.text_point(row, 9, 0).unwrap(),
        )
    });
    let mut vcx = VisualTestContext::from_window(window, cx);
    vcx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    vcx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    vcx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    let selected = pane.read_with(cx, |p, _| p.selected_text());
    assert_eq!(selected.as_deref(), Some("let t"));
    // The selection is painted in the theme's text selection colour (`ui.text_selection_bg`), not in the
    // row selection's.
    frames(cx, window, 3);
    let (text_bg, row_bg) = cx.update(|cx| {
        let skin = cx.global::<gitpoulpi_desktop::theme::Skin>();
        (skin.text_selection, skin.selection)
    });
    assert_ne!(text_bg, row_bg, "two distinct colours");
    assert_eq!(
        gitpoulpi_desktop::util::select_text::lit_colour("diff"),
        Some(text_bg)
    );
    // `y` copies the selection (the diff's own key, through the shared keymap).
    press(cx, window, "y");
    let copied = cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(copied.as_deref(), Some("let t"));
    let said = notice(cx, &ws);
    assert!(said.contains("let t"), "{said}");

    // Without a selection the keyboard copies the line under the cursor, or the `v` range.
    pane.update(cx, |p, cx| {
        p.clear_text_selection(cx);
        p.set_cursor(row, false, cx);
    });
    press(cx, window, "y");
    let line = cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(
        line.as_deref(),
        Some("    let total = compute(2); // changed")
    );
    // Copy Hunk takes every line of the hunk (Inline: the removed and the added line both).
    run(cx, window, "palette.copy_hunk");
    let hunk = cx.read_from_clipboard().and_then(|c| c.text()).unwrap();
    assert!(
        hunk.contains("let total = 1;") && hunk.contains("compute(2)"),
        "{hunk}"
    );
    let _ = CopyWhat::Hunk;
    // Nothing selected: Copy Selected Text says so and leaves the clipboard alone.
    run(cx, window, "palette.copy_selected_text");
    assert_eq!(
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
        Some(hunk.as_str())
    );
}
