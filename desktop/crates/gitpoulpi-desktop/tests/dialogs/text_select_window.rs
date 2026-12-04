//! Selectable text in the help popup and the Activity Log, with a real mouse and real keys (the terminal
//! UI's `pty_text_select_help` and `pty_text_select_activity`): a drag over the words paints exactly them
//! in the text selection colour, `Ctrl+C` copies them and the status line says so, the keyboard focus
//! stays where it was, `Esc` drops the selection first (the popup stays), and a plain click selects
//! nothing and keeps its own meaning.

use crate::select_common::*;

use gitpoulpi_desktop::app::{self, Overrides};
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::help::{self, Line};
use gitpoulpi_i18n::msg;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext};

fn open_window(cx: &mut TestAppContext, repo: &std::path::Path) -> AnyWindowHandle {
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    let backend = Backend::start(repo).unwrap();
    cx.executor().allow_parking();
    cx.update(|cx| {
        app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(dir.path())),
            &Overrides::default(),
        )
        .unwrap()
    });
    std::mem::forget(dir);
    let (window, _) = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    cx.run_until_parked();
    window
}

fn dialog_open(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    cx.update_window(window, |_, w, cx| w.has_active_dialog(cx))
        .unwrap()
}

#[gpui_kit::test]
fn a_drag_over_the_help_selects_it_ctrl_c_copies_it_and_esc_drops_it(cx: &mut TestAppContext) {
    isolate_process_env();
    help::set_tab(0);
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let window = open_window(cx, repo.root());
    key(cx, window, "?");
    assert!(dialog_open(cx, window), "? opens the help");
    let lines = cx.update(|cx| help::current(cx).unwrap().read(cx).lines().to_vec());
    // The first key row: its key column and its description.
    let (ix, keys, text) = lines
        .iter()
        .enumerate()
        .find_map(|(i, l)| match l {
            Line::Item { keys, text, .. } if text.contains(' ') => {
                Some((i, keys.clone(), text.clone()))
            }
            _ => None,
        })
        .expect("a key row");
    let keys_id = format!("help-text-{ix}-0");
    let text_id = format!("help-text-{ix}-1");
    let before = focused(cx, window);
    mark_clipboard(cx);

    // A drag over the key column lights exactly those characters, in the text selection colour.
    drag_over(cx, window, &keys_id, 0..keys.len());
    assert_eq!(lit(cx, window), vec![(keys_id.clone(), keys.clone())]);
    assert_eq!(
        select_text_colour(&keys_id),
        selection_colour(cx),
        "painted in ui.text_selection_bg"
    );
    assert_eq!(focused(cx, window), before, "the drag keeps the focus");
    // Ctrl+C copies them; the status line echoes what went to the clipboard.
    key(cx, window, copy_key());
    assert_eq!(clipboard(cx).as_deref(), Some(keys.as_str()));
    assert_eq!(
        status(cx),
        msg::input::copied(msg::input::WHAT_SELECTION.get(), keys.clone())
    );

    // Part of the description: exactly its first word.
    let word = text.split(' ').next().unwrap().to_string();
    drag_over(cx, window, &text_id, 0..word.len());
    assert_eq!(lit(cx, window), vec![(text_id.clone(), word.clone())]);
    key(cx, window, copy_key());
    assert_eq!(clipboard(cx).as_deref(), Some(word.as_str()));

    // Across the key column into the description: one row, as the terminal UI's (the keys, the blanks up
    // to its text column, the words), not two lines.
    let from = point_in(cx, window, &keys_id, 0);
    let next = point_in(cx, window, &text_id, word.len());
    drag(
        cx,
        window,
        from,
        gpui_kit::Point::new(next.x - gpui_kit::px(2.0), next.y),
    );
    let row = format!(
        "{keys}{}{word}",
        " ".repeat(gitpoulpi_app::help_text::key_gap(&keys))
    );
    assert_eq!(selected(cx, window).trim_end(), row);
    key(cx, window, copy_key());
    assert_eq!(clipboard(cx).as_deref(), Some(row.as_str()));

    // Esc drops the selection first; the popup stays.
    key(cx, window, "escape");
    assert!(
        lit(cx, window).is_empty(),
        "Esc dropped the selection: {:?}",
        lit(cx, window)
    );
    assert!(dialog_open(cx, window), "the popup stays");
    assert_eq!(focused(cx, window), before);

    // A plain click on the text selects nothing.
    let at = point_in(cx, window, &text_id, 1);
    click(cx, window, at);
    assert!(
        lit(cx, window).is_empty(),
        "a click selected text: {:?}",
        lit(cx, window)
    );
    assert!(selected(cx, window).is_empty());
    // A double-click selects no word either (the terminal UI's popup has no word selection).
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    for count in [1, 2] {
        v.simulate_event(gpui_kit::MouseDownEvent {
            position: at,
            modifiers: gpui_kit::Modifiers::default(),
            button: gpui_kit::MouseButton::Left,
            click_count: count,
            first_mouse: false,
        });
        v.simulate_event(gpui_kit::MouseUpEvent {
            position: at,
            modifiers: gpui_kit::Modifiers::default(),
            button: gpui_kit::MouseButton::Left,
            click_count: count,
        });
    }
    frames(cx, window);
    assert!(
        selected(cx, window).is_empty(),
        "a double-click selected a word"
    );

    // Without a selection Esc keeps its meaning: it closes the popup.
    key(cx, window, "escape");
    assert!(!dialog_open(cx, window), "Esc closes the popup");
}

fn select_text_colour(id: &str) -> gpui_kit::Hsla {
    gitpoulpi_desktop::util::select_text::painted(id)
        .expect("painted")
        .color
}
