//! WS (whitespace glyphs) and Ignore whitespace, drawn into a `TestBackend`.

use super::*;
use crate::th;
use crate::ws_glyphs::{EOL, SPACE, TAB};
use ratatui::backend::TestBackend;
use ratatui::widgets::Paragraph;
use ratatui::Terminal;

fn ws_file() -> FileDiff {
    file(vec![hunk(vec![
        line(LineOrigin::Context, "fn a() {"),
        line(LineOrigin::Delete, "\tx = 1;"),
        line(LineOrigin::Add, "\tx  = 2;"),
        line(LineOrigin::Context, "}"),
    ])])
}

fn opts(
    mode: DiffViewMode,
    glyphs: bool,
    ignore: bool,
    wrap: bool,
    width: u16,
) -> DiffRenderOpts<'static> {
    DiffRenderOpts {
        mode,
        hunks_only: true,
        ignore_whitespace: ignore,
        whitespace_glyphs: glyphs,
        word_wrap: wrap,
        width,
        h_offset: 0,
        full_file: None,
        lfs_raw: false,
        lfs_local: None,
        intraline: false,
    }
}

/// The render drawn into a buffer, as the view paints it.
fn draw(r: &DiffRender, width: u16) -> ratatui::buffer::Buffer {
    let mut terminal = Terminal::new(TestBackend::new(width, r.lines.len() as u16)).unwrap();
    terminal
        .draw(|frame| frame.render_widget(Paragraph::new(r.lines.clone()), frame.area()))
        .unwrap();
    terminal.backend().buffer().clone()
}

fn row_text(buf: &ratatui::buffer::Buffer, y: u16) -> String {
    (0..buf.area.width)
        .map(|x| buf[(x, y)].symbol().to_string())
        .collect()
}

/// WS on: a space is `·`, a tab `→` and its blanks to the stop, the line's
/// end `¬`, each glyph in the muted colour on the line's own background;
/// the rows, columns and copied text are the plain ones. WS off draws none.
#[test]
fn ws_draws_spaces_tabs_and_line_ends_as_muted_glyphs() {
    let width = 40;
    let on = render_diff_with(
        &ws_file(),
        &opts(DiffViewMode::Inline, true, false, false, width),
    );
    let off = render_diff_with(
        &ws_file(),
        &opts(DiffViewMode::Inline, false, false, false, width),
    );
    assert_eq!(on.lines.len(), off.lines.len(), "same rows");
    let buf = draw(&on, width);
    // Row 3 is the added line: `+` marker, then the text.
    let added = row_text(&buf, 3);
    let text_x = GUTTER_WIDTH as u16 + 1;
    let tab = crate::editor_buffer::tab_width();
    let expected = format!("{TAB}{}x{SPACE}{SPACE}={SPACE}2;{EOL}", " ".repeat(tab - 1));
    assert!(
        added[text_x as usize..].starts_with(&expected),
        "{added:?} should show {expected:?}"
    );
    let muted = Some(th().ui.muted);
    let added_bg = buf[(text_x + tab as u16, 3)].style().bg;
    for (i, c) in expected.chars().enumerate() {
        let cell = &buf[(text_x + i as u16, 3)];
        if matches!(c, SPACE | TAB | EOL) {
            assert_eq!(cell.style().fg, muted, "{c:?} at {i} is muted");
        } else if c != ' ' {
            assert_ne!(
                cell.style().fg,
                muted,
                "{c:?} at {i} keeps the line's colour"
            );
        }
        assert_eq!(
            cell.style().bg,
            added_bg,
            "{c:?} at {i} keeps the line's background"
        );
    }
    // Copying gives the real text, tab and double space included.
    assert_eq!(on.text.sides[0][2], "\tx  = 2;");
    // WS off: no glyph anywhere.
    let plain_buf = draw(&off, width);
    for y in 0..off.lines.len() as u16 {
        let row = row_text(&plain_buf, y);
        assert!(!row.contains([SPACE, TAB, EOL]), "{row:?}");
    }
}

/// Split draws the glyphs on both sides, and an empty line still shows its end.
#[test]
fn ws_in_split_marks_both_sides_and_blank_lines() {
    let f = file(vec![hunk(vec![
        line(LineOrigin::Delete, "a b"),
        line(LineOrigin::Add, "a  b"),
        line(LineOrigin::Context, ""),
    ])]);
    let width = 60;
    let r = render_diff_with(&f, &opts(DiffViewMode::Split, true, false, false, width));
    let buf = draw(&r, width);
    let pair = row_text(&buf, 1);
    assert!(pair.contains(&format!("a{SPACE}b{EOL}")), "{pair:?}");
    assert!(pair.contains(&format!("a{SPACE}{SPACE}b{EOL}")), "{pair:?}");
    let blank = row_text(&buf, 2);
    assert_eq!(blank.matches(EOL).count(), 2, "{blank:?}");
}

/// Word wrap still breaks at the blanks with WS on (a `·` is not a letter to
/// keep together), and only the line's last row carries `¬`.
#[test]
fn ws_with_word_wrap_breaks_at_blanks_and_ends_once() {
    let f = file(vec![hunk(vec![line(
        LineOrigin::Add,
        "alpha beta gamma delta",
    )])]);
    let width = (GUTTER_WIDTH + 1 + 12) as u16;
    let on = render_diff_with(&f, &opts(DiffViewMode::Inline, true, false, true, width));
    let off = render_diff_with(&f, &opts(DiffViewMode::Inline, false, false, true, width));
    assert_eq!(on.lines.len(), off.lines.len(), "the same wrap points");
    let rows = plain(&on.lines);
    assert!(rows[1].contains(&format!("alpha{SPACE}beta")), "{rows:?}");
    let ends: usize = rows.iter().map(|r| r.matches(EOL).count()).sum();
    assert_eq!(ends, 1, "{rows:?}");
    assert!(rows.last().unwrap().ends_with(EOL), "{rows:?}");
}

/// Ignore whitespace hides a re-indented line (a whitespace-only change
/// beyond a trailing blank), leaves the real change, and with only
/// whitespace changes shows the notice; off, every change shows.
#[test]
fn ignore_whitespace_hides_reindented_lines_and_keeps_real_changes() {
    let f = file(vec![hunk(vec![
        line(LineOrigin::Delete, "  keep();"),
        line(LineOrigin::Delete, "old();"),
        line(LineOrigin::Add, "\tkeep();"),
        line(LineOrigin::Add, "new();"),
    ])]);
    let width = 50;
    let shown =
        plain(&render_diff_with(&f, &opts(DiffViewMode::Inline, false, false, false, width)).lines);
    let ignored =
        plain(&render_diff_with(&f, &opts(DiffViewMode::Inline, false, true, false, width)).lines);
    let changed = |rows: &[String]| {
        rows.iter()
            .filter(|r| {
                r.chars()
                    .nth(GUTTER_WIDTH)
                    .is_some_and(|c| c == '+' || c == '-')
            })
            .count()
    };
    assert_eq!(changed(&shown), 4, "{shown:?}");
    assert_eq!(changed(&ignored), 2, "{ignored:?}");
    let only_ws = file(vec![hunk(vec![
        line(LineOrigin::Delete, "  keep();"),
        line(LineOrigin::Add, "\tkeep( );"),
    ])]);
    let r = render_diff_with(
        &only_ws,
        &opts(DiffViewMode::Inline, false, true, false, width),
    );
    assert_eq!(
        plain(&r.lines),
        vec![gitpoulpi_i18n::msg::diff_view::NOTICE_WHITESPACE_ONLY
            .get()
            .to_string()]
    );
}

/// The `⋯` menu row names Ignore whitespace with its checkbox mark, read
/// from the toggles the open view published.
#[test]
fn the_menu_row_shows_the_ignore_whitespace_state() {
    let _guard = crate::live_settings::DIFF_VIEW_PREFS_TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut prefs = crate::live_settings::DiffViewPrefs::const_default();
    crate::live_settings::install_diff_view_prefs(prefs);
    let off = crate::button_bar::OverflowItem::Diff(DiffBarButton::IgnoreWhitespace).label();
    prefs.ignore_whitespace = true;
    crate::live_settings::install_diff_view_prefs(prefs);
    let on = crate::button_bar::OverflowItem::Diff(DiffBarButton::IgnoreWhitespace).label();
    crate::live_settings::install_diff_view_prefs(
        crate::live_settings::DiffViewPrefs::const_default(),
    );
    let word = gitpoulpi_i18n::msg::diff_view::B_IGNORE_WS.get();
    assert_eq!(
        off,
        format!("{} {word}", crate::dialog_kit::checkbox_mark(false))
    );
    assert_eq!(
        on,
        format!("{} {word}", crate::dialog_kit::checkbox_mark(true))
    );
}
