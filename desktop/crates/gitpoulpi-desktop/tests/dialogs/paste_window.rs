//! Ctrl+V and Shift+Insert paste the clipboard into every text input, with the terminal UI's per-field rules
//! (`crates/gitpoulpi-tui/src/paste_key.rs`): a single-line field drops every control character (newlines
//! included), a several-line field keeps its line breaks, a number keeps its digits. One test per kind of
//! input, with the real key chords on the real window and a real clipboard.

use crate::commit_ops_common::press;
use crate::gesture_common::*;
use crate::tabs_common::*;

use gitpoulpi_desktop::app::tabs::store::SessionStore;
use gitpoulpi_desktop::app::Launch;
use gitpoulpi_desktop::clone_view::{self, CloneView};
use gitpoulpi_desktop::commands::context::WindowState;
use gitpoulpi_desktop::commands::palette;
use gitpoulpi_desktop::help;
use gpui_kit::{AppContext as _, ClipboardItem, Entity, TestAppContext, VisualTestContext};

/// What a clipboard holds when the text comes from a web page or a terminal: a line break and a control
/// character in the middle of it.
const MESSY: &str = "ab\r\ncd\u{7}e";

fn home(cx: &mut TestAppContext) -> (Win, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let _ = SessionStore::new(
        Some(gitpoulpi_config::ConfigPaths::for_dir(dir.path())),
        "home",
    );
    let outside = tempfile::tempdir().unwrap();
    let w = launch_in(
        cx,
        Launch {
            repo: outside.path().to_path_buf(),
            session: Some("home".into()),
            ..Launch::default()
        },
        dir,
    );
    (w, outside)
}

fn clip(cx: &mut TestAppContext, text: &str) {
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(text.to_string())));
}

fn click_on(cx: &mut TestAppContext, w: &Win, sel: &'static str) {
    settle(cx, w.window);
    let at = VisualTestContext::from_window(w.window, cx)
        .debug_bounds(sel)
        .unwrap_or_else(|| panic!("`{sel}` was not drawn"))
        .center();
    click_at(cx, w.window, at, gpui_kit::Modifiers::default());
}

#[gpui_kit::test]
fn a_single_line_field_takes_both_chords_and_drops_control_characters(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    w.run(cx, "global.clone");
    click_on(cx, &w, "clone-url");
    let v: Entity<CloneView> = cx.update(|cx| clone_view::current(cx)).unwrap();
    let url = |cx: &mut TestAppContext| v.read_with(cx, |v, cx| v.values(cx).0);
    clip(cx, MESSY);
    press(cx, w.window, "ctrl-v");
    assert_eq!(url(cx), "abcde", "Ctrl+V");
    press(cx, w.window, "ctrl-u");
    assert_eq!(url(cx), "");
    press(cx, w.window, "shift-insert");
    assert_eq!(url(cx), "abcde", "Shift+Insert");
    // Pasting twice appends twice: one paste per chord.
    press(cx, w.window, "shift-insert");
    assert_eq!(url(cx), "abcdeabcde");
}

#[gpui_kit::test]
fn the_help_filter_takes_a_paste_on_one_line(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    press(cx, w.window, "?");
    let view = cx.update(|cx| help::current(cx)).expect("help is open");
    let all = view.read_with(cx, |v, _| v.lines().len());
    clip(cx, "pal\r\nette");
    press(cx, w.window, "ctrl-v");
    assert_eq!(view.read_with(cx, |v, cx| v.filter(cx)), "palette");
    let narrowed = view.read_with(cx, |v, _| v.lines().len());
    assert!(narrowed > 0 && narrowed < all, "{narrowed} of {all}");
    press(cx, w.window, "escape");
    clip(cx, "tab");
    press(cx, w.window, "shift-insert");
    assert_eq!(view.read_with(cx, |v, cx| v.filter(cx)), "tab");
}

#[gpui_kit::test]
fn the_palette_query_takes_a_paste_on_one_line(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    let picker = cx
        .update_window(w.window, |_, win, cx| {
            palette::open_with_state(WindowState::default(), win, cx)
        })
        .unwrap();
    cx.run_until_parked();
    let all = picker.read_with(cx, |p, _| p.rows().len());
    clip(cx, "sta\nsh\u{7}");
    press(cx, w.window, "ctrl-v");
    let rows = picker.read_with(cx, |p, _| {
        p.rows()
            .iter()
            .map(|r| r.label.to_lowercase())
            .collect::<Vec<_>>()
    });
    assert!(
        !rows.is_empty() && rows.len() < all,
        "{} of {all}",
        rows.len()
    );
    // The same rows as the text "stash" typed (the line break and the bell are gone).
    cx.update_window(w.window, |_, win, cx| {
        picker.update(cx, |p, cx| p.set_query("stash", win, cx))
    })
    .unwrap();
    let typed = picker.read_with(cx, |p, _| {
        p.rows()
            .iter()
            .map(|r| r.label.to_lowercase())
            .collect::<Vec<_>>()
    });
    assert_eq!(rows, typed);
    press(cx, w.window, "ctrl-a");
    press(cx, w.window, "ctrl-v");
    press(cx, w.window, "ctrl-a");
    clip(cx, "zzzqqq");
    press(cx, w.window, "shift-insert");
    assert!(
        picker.read_with(cx, |p, _| p.rows().is_empty()),
        "Shift+Insert replaced the selection"
    );
}

/// The terminal sent a paste to the dialog underneath a palette opened over it (da9260755): the palette's
/// query stayed empty. Here a real Ctrl+V and typed keys must land in the palette's query and never in the
/// dialog's field drawn below.
#[gpui_kit::test]
fn a_paste_and_typed_keys_over_a_dialog_go_to_the_palette_not_the_dialog(cx: &mut TestAppContext) {
    let (w, _o) = home(cx);
    w.run(cx, "global.clone");
    click_on(cx, &w, "clone-url");
    let v: Entity<CloneView> = cx.update(|cx| clone_view::current(cx)).unwrap();
    let url = |cx: &mut TestAppContext| v.read_with(cx, |v, cx| v.values(cx).0);
    let picker = cx
        .update_window(w.window, |_, win, cx| {
            palette::open_with_state(WindowState::default(), win, cx)
        })
        .unwrap();
    cx.run_until_parked();
    let all = picker.read_with(cx, |p, _| p.rows().len());
    let query = |cx: &mut TestAppContext| picker.read_with(cx, |p, cx| p.query_text(cx));
    clip(cx, "sta\nsh");
    press(cx, w.window, "ctrl-v");
    assert_eq!(query(cx), "stash", "the paste reached the palette");
    assert_eq!(url(cx), "", "and not the dialog under it");
    let rows = picker.read_with(cx, |p, _| p.rows().len());
    assert!(rows > 0 && rows < all, "{rows} of {all}");
    press(cx, w.window, "ctrl-a");
    cx.simulate_input(w.window, "pul");
    cx.run_until_parked();
    assert_eq!(query(cx), "pul", "typed keys reach the palette");
    assert_eq!(url(cx), "", "typed keys stay out of the dialog");
}

#[gpui_kit::test]
fn the_commit_message_takes_a_paste_one_line_for_the_summary_and_lines_for_the_description(
    cx: &mut TestAppContext,
) {
    use crate::commit_ops_common::{open, wait_until};
    gitpoulpi_testkit::isolate_process_env();
    let repo = gitpoulpi_testkit::FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "changed\n").unwrap();
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_working_changes())
    });
    settle(cx, window);
    let at = centre(cx, window, "composer-summary");
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    clip(cx, "feat: a\r\nb\u{7}");
    press(cx, window, "ctrl-v");
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.right.read(cx).summary_text(cx)),
        "feat: ab",
        "the summary is one line"
    );
    press(cx, window, "shift-insert");
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.right.read(cx).summary_text(cx)),
        "feat: abfeat: ab",
        "Shift+Insert too"
    );
    let at = centre(cx, window, "composer-description");
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    clip(cx, "l1\r\nl2\u{7}");
    press(cx, window, "ctrl-v");
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.right.read(cx).description_text(cx)),
        "l1\nl2",
        "the description keeps its lines"
    );
}
