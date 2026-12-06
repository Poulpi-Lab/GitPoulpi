//! Text selection in the file-content views with a real mouse and real keys (the terminal UI's
//! `text_select` in the File View, Blame and File History): a drag over the code selects it, painted in
//! `ui.text_selection_bg`; `Ctrl+C` copies the rows joined with line breaks and the status line says
//! "copied the selection (...)"; `Esc` drops the selection first and the view stays; the press still picks
//! the row, a plain click selects no text; a double click selects the word; a drag from the gutter takes
//! whole lines, never the line numbers or the blame annotation.

use crate::commit_ops_common::*;
use crate::select_common::{clipboard, copy_key, drag, frames, key, mark_clipboard, status};

use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::file_views::insight::InsightPanel;
use gitpoulpi_desktop::ref_target::FileSide;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::history_model::ViewMode;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{
    AnyWindowHandle, Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext,
    VisualTestContext,
};

/// `wait_until` that also moves the executor's clock (selection debounces are timers).
fn wait(cx: &mut TestAppContext, what: &str, mut done: impl FnMut(&mut TestAppContext) -> bool) {
    wait_until(cx, what, |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(60));
        done(cx)
    });
}

fn file_repo() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file(
            "f.txt",
            "alpha beta gamma\nsecond line here\nthird\n",
            "add f",
        )
        .unwrap()
        .build()
}

/// The File View (`file_view`) or Blame (`blame`) of f.txt at HEAD.
fn open_view(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    palette: &'static str,
) -> (AnyWindowHandle, Entity<Workspace>, Entity<InsightPanel>) {
    let (window, ws) = open_log(cx, repo, 2);
    // The column shows every commit: a remembered File list would turn the view into a History.
    remember_all(cx, &ws);
    select(cx, &ws, oid_of_head(repo));
    ws.update(cx, |ws, cx| {
        ws.right
            .update(cx, |r, cx| r.select_file("f.txt", FileSide::Commit, cx))
    });
    run(cx, window, palette);
    wait(cx, "the file's lines", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.insight_view().is_some_and(|i| i.read(cx).rows() == 3)
        })
    });
    let panel = ws
        .read_with(cx, |ws, _| ws.insight_view().cloned())
        .unwrap();
    frames(cx, window);
    (window, ws, panel)
}

fn point(
    cx: &mut TestAppContext,
    panel: &Entity<InsightPanel>,
    row: usize,
    col: usize,
) -> Point<Pixels> {
    panel
        .read_with(cx, |p, _| p.text_point(row, col))
        .unwrap_or_else(|| panic!("row {row} col {col} is not painted"))
}

fn sel(cx: &mut TestAppContext, panel: &Entity<InsightPanel>) -> Option<String> {
    panel.read_with(cx, |p, _| p.selected_text())
}

fn click_at(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>, count: usize) {
    let mut v = VisualTestContext::from_window(window, cx);
    let m = Modifiers::default();
    v.simulate_mouse_move(at, None, m);
    for c in 1..=count {
        v.simulate_event(gpui_kit::MouseDownEvent {
            position: at,
            modifiers: m,
            button: MouseButton::Left,
            click_count: c,
            first_mouse: false,
        });
        v.simulate_event(gpui_kit::MouseUpEvent {
            position: at,
            modifiers: m,
            button: MouseButton::Left,
            click_count: c,
        });
    }
    v.run_until_parked();
    frames(cx, window);
}

fn text_selection_colour(cx: &mut TestAppContext) -> gpui_kit::Hsla {
    cx.update(|cx| {
        let skin = cx.global::<gitpoulpi_desktop::theme::Skin>();
        assert_ne!(skin.text_selection, skin.selection, "two distinct colours");
        skin.text_selection
    })
}

#[gpui_kit::test]
fn a_drag_over_the_file_view_selects_the_code_and_ctrl_c_copies_it(cx: &mut TestAppContext) {
    let repo = file_repo();
    let (window, ws, panel) = open_view(cx, &repo, "palette.file_view");
    mark_clipboard(cx);

    // A drag from the "b" of "beta" on line 1 to the "c" of "second" on line 2: both chars are taken.
    let (from, to) = (point(cx, &panel, 0, 6), point(cx, &panel, 1, 2));
    drag(cx, window, from, to);
    assert_eq!(sel(cx, &panel).as_deref(), Some("beta gamma\nsec"));
    // The press picked its row, as a click there does; the keyboard is the view's.
    assert_eq!(panel.read_with(cx, |p, _| p.cursor()), 0);
    // Painted in the theme's text selection colour.
    gitpoulpi_desktop::util::select_text::forget_painted();
    frames(cx, window);
    assert_eq!(
        gitpoulpi_desktop::util::select_text::lit_colour("file-view"),
        Some(text_selection_colour(cx))
    );

    key(cx, window, copy_key());
    assert_eq!(clipboard(cx).as_deref(), Some("beta gamma\nsec"));
    assert_eq!(
        status(cx),
        msg::input::copied(msg::diff_view::WHAT_SELECTION.get(), "beta gamma sec")
    );

    // Esc drops the selection first; the view stays.
    key(cx, window, "escape");
    assert_eq!(sel(cx, &panel), None);
    assert!(ws.read_with(cx, |ws, _| ws.insight_view().is_some()));

    // A plain click picks its row and selects no text; Ctrl+C then copies that line.
    let at = point(cx, &panel, 2, 1);
    click_at(cx, window, at, 1);
    assert_eq!(sel(cx, &panel), None, "a click selected text");
    assert_eq!(panel.read_with(cx, |p, _| p.cursor()), 2);
    key(cx, window, copy_key());
    assert_eq!(clipboard(cx).as_deref(), Some("third"));

    // A double click selects the word under the pointer.
    let at = point(cx, &panel, 1, 8);
    click_at(cx, window, at, 2);
    assert_eq!(sel(cx, &panel).as_deref(), Some("line"));

    // Without a selection Esc keeps its meaning: it closes the view.
    key(cx, window, "escape");
    key(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.insight_view().is_none()));
}

#[gpui_kit::test]
fn a_drag_from_the_blame_gutter_copies_whole_code_lines_without_the_annotation(
    cx: &mut TestAppContext,
) {
    let repo = file_repo();
    let (window, _ws, panel) = open_view(cx, &repo, "palette.blame");
    assert!(panel.read_with(cx, |p, _| p.blame_state().is_some()));
    mark_clipboard(cx);
    // From the line number of line 1 (left of its code) to past the end of line 2.
    let start = point(cx, &panel, 0, 0);
    let from = Point::new(start.x - gpui_kit::px(12.0), start.y);
    let end = point(cx, &panel, 1, "second line here".len());
    drag(
        cx,
        window,
        from,
        Point::new(end.x + gpui_kit::px(4.0), end.y),
    );
    assert_eq!(
        sel(cx, &panel).as_deref(),
        Some("alpha beta gamma\nsecond line here")
    );
    key(cx, window, copy_key());
    assert_eq!(
        clipboard(cx).as_deref(),
        Some("alpha beta gamma\nsecond line here")
    );
    assert!(!panel.read_with(cx, |p, _| p.card_open()), "no card opened");
}

#[gpui_kit::test]
fn the_file_of_a_file_history_selects_and_copies_and_esc_drops_the_selection_first(
    cx: &mut TestAppContext,
) {
    let repo = file_repo();
    let (window, ws) = open_log(cx, &repo, 2);
    select(cx, &ws, oid_of_head(&repo));
    ws.update(cx, |ws, cx| {
        ws.right
            .update(cx, |r, cx| r.select_file("f.txt", FileSide::Commit, cx))
    });
    run(cx, window, "palette.history");
    wait(cx, "the history", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.history_view()
                .is_some_and(|h| h.read(cx).model().entries.len() == 1)
        })
    });
    let history = ws
        .read_with(cx, |ws, _| ws.history_view().cloned())
        .unwrap();
    frames(cx, window);
    key(cx, window, "o");
    wait(cx, "the file", |cx| {
        history.read_with(cx, |h, cx| {
            h.insight().is_some_and(|i| i.read(cx).rows() == 3)
        })
    });
    frames(cx, window);
    let panel = history.read_with(cx, |h, _| h.insight().cloned()).unwrap();
    mark_clipboard(cx);

    let (from, to) = (point(cx, &panel, 2, 0), point(cx, &panel, 2, 4));
    drag(cx, window, from, Point::new(to.x + gpui_kit::px(3.0), to.y));
    assert_eq!(sel(cx, &panel).as_deref(), Some("third"));
    key(cx, window, copy_key());
    assert_eq!(clipboard(cx).as_deref(), Some("third"));

    key(cx, window, "escape");
    assert_eq!(sel(cx, &panel), None);
    assert_eq!(
        history.read_with(cx, |h, _| h.mode()),
        ViewMode::File,
        "Esc dropped the selection, the File side stays"
    );
}

/// The palette inside the File View as the terminal UI's: `Copy Selected Text` is greyed until text is
/// dragged over (it read no selection before), then copies it; `Copy Line` copies the cursor line whatever
/// is selected.
#[gpui_kit::test]
fn the_palette_copy_rows_follow_the_file_views_selection(cx: &mut TestAppContext) {
    use gitpoulpi_app::palette::availability::unavailable_reason;
    use gitpoulpi_app::palette::PaletteCommand as P;
    use gitpoulpi_desktop::commands::{self, context::window_state, Command};
    use gpui_kit::AppContext as _;
    let repo = file_repo();
    let (window, _ws, panel) = open_view(cx, &repo, "palette.file_view");
    let reason = |cx: &mut TestAppContext, c: P| {
        cx.update_window(window, |_, w, cx| {
            unavailable_reason(c, window_state(w, cx).palette_context())
        })
        .unwrap()
    };
    assert_eq!(
        reason(cx, P::CopySelectedText),
        Some(msg::palette::WHY_NO_TEXT_SELECTED_DRAG_OVER_THE_TEXT_FIRST.get())
    );
    let (from, to) = (point(cx, &panel, 0, 6), point(cx, &panel, 0, 9));
    drag(cx, window, from, to);
    assert_eq!(reason(cx, P::CopySelectedText), None);
    mark_clipboard(cx);
    let run = |cx: &mut TestAppContext, c: P| {
        cx.update_window(window, |_, w, cx| commands::run(Command::Palette(c), w, cx))
            .unwrap();
        cx.run_until_parked();
    };
    run(cx, P::CopySelectedText);
    assert_eq!(clipboard(cx).as_deref(), Some("beta"));
    run(cx, P::CopyLine);
    assert_eq!(clipboard(cx).as_deref(), Some("alpha beta gamma"));
}
