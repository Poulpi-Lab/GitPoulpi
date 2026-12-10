//! Headless tests of the open diff's toggles: only the hunks or the whole file (`Shift+H`), a Git LFS
//! pointer as its card or raw text (`r`), the minimap (`Shift+M`) and the encoding the file is read in
//! (`Shift+C`), on the real main window with a fixture repository and a temporary config directory.

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::panels::diff::DiffPane;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_i18n::msg;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

const POINTER_1: &str = "version https://git-lfs.github.com/spec/v1\noid sha256:1111111111111111111111111111111111111111111111111111111111111111\nsize 12\n";
const POINTER_2: &str = "version https://git-lfs.github.com/spec/v1\noid sha256:2222222222222222222222222222222222222222222222222222222222222222\nsize 34\n";

fn numbered(n: usize) -> String {
    (1..=n).map(|i| format!("line {i}\n")).collect()
}

/// Three committed files, each edited in the working tree: `notes.txt` (a long text, one line in the
/// middle rewritten), `big.bin` (an LFS pointer for another object) and `latin.txt` (read as Latin-1 now).
pub(crate) fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("notes.txt", &numbered(40), "add notes")
        .unwrap()
        .commit_file("big.bin", POINTER_1, "add pointer")
        .unwrap()
        .commit_file("latin.txt", "plain\n", "add latin")
        .unwrap()
        .build();
    std::fs::write(
        repo.root().join("notes.txt"),
        numbered(40).replace("line 20\n", "line twenty\n"),
    )
    .unwrap();
    std::fs::write(repo.root().join("big.bin"), POINTER_2).unwrap();
    std::fs::write(repo.root().join("latin.txt"), b"caf\xe9\n").unwrap();
    repo
}

pub(crate) fn frames(cx: &mut TestAppContext, window: AnyWindowHandle, n: usize) {
    for _ in 0..n {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

/// Opens the window and the working-tree diff of `file` (its row in the Unstaged list).
pub(crate) fn open_diff(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    file: &str,
) -> (
    AnyWindowHandle,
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
        }) == 3
            && ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_working_changes())
    });
    let ix = ["big.bin", "latin.txt", "notes.txt"]
        .iter()
        .position(|f| *f == file)
        .unwrap();
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.click_row(StatusSection::Unstaged, ix, NONE, cx)
        })
    });
    run(cx, window, "status.open_diff");
    let pane = ws.read_with(cx, |ws, _| ws.diff.clone());
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
            && pane.read_with(cx, |p, _| {
                p.current_path() == Some(file.into()) && p.row_count() > 1
            })
    });
    frames(cx, window, 3);
    (window, ws, pane)
}

fn text_of(cx: &mut TestAppContext, pane: &Entity<DiffPane>, row: usize) -> String {
    pane.read_with(cx, |p, cx| {
        p.row_pieces(row, 0, cx)
            .iter()
            .map(|(t, ..)| t.as_str())
            .collect()
    })
}

/// Row `row` as drawn, whitespace glyphs included.
fn shown_text(cx: &mut TestAppContext, pane: &Entity<DiffPane>, row: usize) -> String {
    pane.read_with(cx, |p, cx| {
        p.shown_row_pieces(row, 0, cx)
            .iter()
            .map(|(t, ..)| t.as_str())
            .collect()
    })
}

pub(crate) fn all_text(cx: &mut TestAppContext, pane: &Entity<DiffPane>) -> String {
    (0..pane.read_with(cx, |p, _| p.row_count()))
        .map(|r| text_of(cx, pane, r))
        .collect::<Vec<_>>()
        .join("\n")
}

#[gpui_kit::test]
fn shift_h_shows_the_whole_file_with_the_hunk_in_place_and_back(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws, pane) = open_diff(cx, &repo, "notes.txt");
    let hunks = pane.read_with(cx, |p, _| p.row_count());
    assert!(pane.read_with(cx, |p, _| p.hunks_only()), "the default");
    assert!(!all_text(cx, &pane).contains("line 1\n"));
    press(cx, window, "shift-h");
    assert!(!pane.read_with(cx, |p, _| p.hunks_only()));
    wait_until(cx, "the whole file", |cx| {
        pane.read_with(cx, |p, _| p.row_count()) > hunks
    });
    let whole = all_text(cx, &pane);
    for n in [1, 2, 19, 21, 40] {
        assert!(whole.contains(&format!("line {n}")), "line {n} is drawn");
    }
    assert!(whole.contains("line twenty"), "the change is in place");
    // 40 lines, one of them replaced by two rows (removed and added), plus the hunk header.
    assert_eq!(
        pane.read_with(cx, |p, _| p.row_count()),
        40 + 1 + 1,
        "{whole}"
    );
    // The hunk's header is still where `n` and `p` land.
    assert_eq!(pane.read_with(cx, |p, _| p.hunk_rows().len()), 1);
    assert_eq!(notice(cx, &ws), msg::input::DIFF_WHOLE_FILE.get());
    // The palette's row does the same.
    run(cx, window, "palette.toggle_diff_hunks_only");
    wait_until(cx, "the hunks again", |cx| {
        pane.read_with(cx, |p, _| p.row_count()) == hunks
    });
    assert_eq!(notice(cx, &ws), msg::input::DIFF_HUNKS_ONLY.get());
}

#[gpui_kit::test]
fn r_shows_a_pointer_as_raw_text_and_the_palette_row_back(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws, pane) = open_diff(cx, &repo, "big.bin");
    let card = pane.read_with(cx, |p, _| p.row_count());
    assert!(!all_text(cx, &pane).contains("version https"), "the card");
    press(cx, window, "r");
    assert!(pane.read_with(cx, |p, _| p.lfs_raw()));
    assert_eq!(
        notice(cx, &ws),
        msg::input::showing_raw_pointer_hint(" (r: back to the LFS card)")
    );
    let raw = all_text(cx, &pane);
    wait_until(cx, "the raw rows", |cx| {
        all_text(cx, &pane).contains("oid sha256:2222")
    });
    assert!(raw.contains("version https") || all_text(cx, &pane).contains("version https"));
    assert_ne!(pane.read_with(cx, |p, _| p.row_count()), card);
    // The palette's row says it without the key, as the terminal UI's does.
    run(cx, window, "palette.lfs_toggle_raw_pointer");
    assert_eq!(notice(cx, &ws), msg::input::SHOWING_LFS_CARD.get());
    wait_until(cx, "the card again", |cx| {
        pane.read_with(cx, |p, _| p.row_count()) == card
    });
}

#[gpui_kit::test]
fn shift_m_toggles_the_minimap_and_keeps_it(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws, _pane) = open_diff(cx, &repo, "notes.txt");
    let on = |cx: &mut TestAppContext| cx.update(|cx| PrefsStore::get(cx).ui().minimap);
    let before = on(cx);
    press(cx, window, "shift-m");
    assert_eq!(on(cx), !before);
    let said = if before {
        msg::diff_actions::MINIMAP_OFF
    } else {
        msg::diff_actions::MINIMAP_ON
    };
    assert_eq!(notice(cx, &ws), said.get(), "the terminal UI's words");
    // Drawn with it on: the strip paints and does not break the diff.
    frames(cx, window, 2);
    run(cx, window, "palette.toggle_minimap");
    assert_eq!(on(cx), before);
    frames(cx, window, 2);
}

#[gpui_kit::test]
fn shift_c_chooses_the_encoding_the_file_is_read_in_and_staging_stays_off(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws, pane) = open_diff(cx, &repo, "latin.txt");
    assert!(
        all_text(cx, &pane).contains("caf\u{fffd}"),
        "{}",
        all_text(cx, &pane)
    );
    press(cx, window, "shift-c");
    let list = ws
        .read_with(cx, |ws, _| ws.encoding_menu().cloned())
        .expect("the encoding list");
    assert_eq!(
        list.read_with(cx, |p, _| p.labels()[0].clone()),
        msg::diff_view::ENC_AUTO_DETECT.get()
    );
    list.update(cx, |p, cx| p.type_text("windows-1252", cx));
    press(cx, window, "enter");
    cx.run_until_parked();
    wait_until(cx, "the text read as Windows-1252", |cx| {
        all_text(cx, &pane).contains("caf\u{e9}")
    });
    assert_eq!(
        pane.read_with(cx, |p, _| p.encoding().map(|c| c.name())),
        Some("Windows-1252")
    );
    assert_eq!(notice(cx, &ws), msg::diff_view::enc_chosen("Windows-1252"));
    // Hunk actions are off while an encoding is chosen.
    run(cx, window, "palette.stage_hunk");
    assert_eq!(notice(cx, &ws), msg::diff_view::ENC_STAGING_OFF.get());
    // Back to auto-detect.
    run(cx, window, "diff.choose_encoding");
    assert!(
        ws.read_with(cx, |ws, _| ws.encoding_menu().is_some()),
        "the list again"
    );
    // It opens on the current encoding; Home goes to Auto-detect.
    press(cx, window, "home enter");
    cx.run_until_parked();
    wait_until(cx, "auto-detect", |cx| {
        pane.read_with(cx, |p, _| p.encoding().is_none())
            && all_text(cx, &pane).contains("caf\u{fffd}")
    });
    assert_eq!(notice(cx, &ws), msg::diff_view::ENC_AUTO_CHOSEN.get());
}

/// Whether any painted row carries a word-level background on top of its row colour.
fn has_changed_words(cx: &mut TestAppContext, pane: &Entity<DiffPane>) -> bool {
    (0..pane.read_with(cx, |p, _| p.row_count())).any(|row| {
        let pieces = pane.read_with(cx, |p, cx| p.row_pieces(row, 0, cx));
        let mut backs: Vec<_> = pieces.iter().map(|(_, _, bg)| *bg).collect();
        backs.dedup();
        backs.len() > 1
    })
}

#[gpui_kit::test]
fn the_palette_toggles_the_changed_words_highlight_and_keeps_it(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws, pane) = open_diff(cx, &repo, "notes.txt");
    let on = |cx: &mut TestAppContext| cx.update(|cx| PrefsStore::get(cx).ui().diff_intraline);
    assert!(on(cx), "on by default");
    assert!(
        has_changed_words(cx, &pane),
        "the changed word is marked: {}",
        all_text(cx, &pane)
    );
    run(cx, window, "palette.toggle_diff_intraline");
    assert!(!on(cx));
    assert_eq!(notice(cx, &ws), msg::diff_actions::INTRALINE_OFF.get());
    wait_until(cx, "the diff without the marks", |cx| {
        frames(cx, window, 1);
        !has_changed_words(cx, &pane)
    });
    run(cx, window, "palette.toggle_diff_intraline");
    assert!(on(cx));
    assert_eq!(notice(cx, &ws), msg::diff_actions::INTRALINE_ON.get());
    wait_until(cx, "the marks again", |cx| {
        frames(cx, window, 1);
        has_changed_words(cx, &pane)
    });
}

#[gpui_kit::test]
fn the_diff_scrolls_sideways_within_its_lines_and_stays_inside(cx: &mut TestAppContext) {
    isolate_process_env();
    let wide = "x".repeat(600);
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("wide.txt", &format!("{wide}\n"), "add wide")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("wide.txt"), format!("{wide}y\n")).unwrap();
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
    let pane = ws.read_with(cx, |ws, _| ws.diff.clone());
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open()) && pane.read_with(cx, |p, _| p.row_count() > 1)
    });
    // Wrapping off: the lines keep their width and the pane scrolls.
    if pane.read_with(cx, |p, _| p.wraps()) {
        run(cx, window, "palette.toggle_word_wrap");
    }
    frames(cx, window, 3);
    assert_eq!(pane.read_with(cx, |p, _| p.scrolled_x()), 0.0);
    pane.update(cx, |p, cx| p.scroll_x(64.0, cx));
    frames(cx, window, 1);
    assert_eq!(pane.read_with(cx, |p, _| p.scrolled_x()), 64.0);
    pane.update(cx, |p, cx| p.scroll_x(-1000.0, cx));
    assert_eq!(
        pane.read_with(cx, |p, _| p.scrolled_x()),
        0.0,
        "never before the start"
    );
    pane.update(cx, |p, cx| p.scroll_x(1.0e7, cx));
    let end = pane.read_with(cx, |p, _| p.scrolled_x());
    assert!(
        end > 64.0 && end < 1.0e7,
        "stops at the end of the lines: {end}"
    );
}

/// `m`, `w` and `s` in the diff say what they did on the status line, in the terminal UI's words (the
/// desktop said nothing).
#[gpui_kit::test]
fn the_layout_wrap_and_whitespace_keys_say_what_they_did(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws, pane) = open_diff(cx, &repo, "notes.txt");
    let split = pane.read_with(cx, |p, _| p.is_split());
    press(cx, window, "m");
    let said = if split {
        msg::input::DIFF_LAYOUT_INLINE
    } else {
        msg::input::DIFF_LAYOUT_SPLIT
    };
    assert_eq!(notice(cx, &ws), said.get());
    let wraps = pane.read_with(cx, |p, _| p.wraps());
    press(cx, window, "w");
    let said = if wraps {
        msg::input::WORD_WRAP_OFF
    } else {
        msg::input::WORD_WRAP_ON
    };
    assert_eq!(notice(cx, &ws), said.get());
    let shown = pane.read_with(cx, |p, _| p.shows_whitespace());
    press(cx, window, "s");
    let said = if shown {
        msg::input::WHITESPACE_HIDDEN
    } else {
        msg::input::WHITESPACE_SHOWN
    };
    assert_eq!(notice(cx, &ws), said.get());
}

/// With whitespace shown (the terminal UI's default) the diff's lines draw their spaces as `·`, their tabs
/// as `→` and their ends as `¬`, in the muted colour; `s` hides them and the plain text is back (the button
/// did nothing visible on lines that differ by more than whitespace).
#[gpui_kit::test]
fn shown_whitespace_draws_spaces_tabs_and_line_ends(cx: &mut TestAppContext) {
    let repo = repo();
    std::fs::write(
        repo.root().join("notes.txt"),
        numbered(40).replace("line 20\n", "\tline twenty  \n"),
    )
    .unwrap();
    let (window, _ws, pane) = open_diff(cx, &repo, "notes.txt");
    assert!(
        pane.read_with(cx, |p, _| p.shows_whitespace()),
        "on by default"
    );
    let row_of = |cx: &mut TestAppContext| {
        (0..pane.read_with(cx, |p, _| p.row_count()))
            .find(|r| text_of(cx, &pane, *r).contains("twenty"))
            .unwrap()
    };
    let row = row_of(cx);
    let shown = shown_text(cx, &pane, row);
    assert!(
        shown.ends_with("\u{2192}   line\u{00B7}twenty\u{00B7}\u{00B7}\u{00AC}"),
        "tab, spaces and the line end visible: {shown:?}"
    );
    let muted = cx.update(|cx| cx.global::<gitpoulpi_desktop::theme::Skin>().diff.muted);
    let pieces = pane.read_with(cx, |p, cx| p.shown_row_pieces(row, 0, cx));
    let eol = pieces.last().unwrap();
    assert_eq!(
        (eol.0.as_str(), eol.1),
        ("\u{00AC}", muted),
        "the glyphs are muted"
    );

    press(cx, window, "s");
    frames(cx, window, 2);
    let row = row_of(cx);
    let plain = shown_text(cx, &pane, row);
    assert!(
        plain.ends_with("    line twenty  ") && !plain.contains('\u{00B7}'),
        "hidden: the plain text {plain:?}"
    );
}
