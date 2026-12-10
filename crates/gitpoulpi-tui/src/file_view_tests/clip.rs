use super::*;

/// Clipping counts characters. A byte-based truncation would panic on
/// the first accented word in a source file.
#[test]
fn clipping_is_by_character_not_byte() {
    assert_eq!(clip("éléphant", 3), "élé");
    assert_eq!(clip("abc", 0), "");
    assert_eq!(clip("a\tb", 3), "a b");
}

/// Falsifies `clip_scrolled` directly: at `h_offset == 0` behavior is
/// unchanged; scrolled past the end shows just the marker rather than
/// panicking or silently returning the untouched string.
#[test]
fn clip_scrolled_matches_clip_at_zero_and_marks_when_scrolled() {
    assert_eq!(clip_scrolled("hello world", 0, 5), clip("hello world", 5));
    assert_eq!(clip_scrolled("hello world", 6, 5), "\u{ab}worl");
    assert_eq!(clip_scrolled("hi", 10, 5), "\u{ab}");
}

/// WS in the File View: a space `·`, a tab (one cell here) `→`, the line's
/// end `¬` when the rest of the line is on screen, the glyphs muted; cell
/// for cell the plain row, so the selection segments hold; and the copied
/// line is the real one. WS off draws the plain row.
#[test]
fn the_file_view_draws_whitespace_glyphs_with_ws_on() {
    use crate::ws_glyphs::{EOL, SPACE, TAB};
    let text = |spans: &[Span<'_>]| spans.iter().map(|s| s.content.as_ref()).collect::<String>();
    let row = glyph_text("\tif a  b", 0, 20);
    assert_eq!(text(&row), format!("{TAB}if{SPACE}a{SPACE}{SPACE}b{EOL}"));
    assert!(row
        .iter()
        .filter(|s| s.content.chars().all(|c| matches!(c, SPACE | TAB | EOL)))
        .all(|s| s.style.fg == Some(crate::th().ui.muted)));
    assert_eq!(
        text(&row).chars().count() - 1,
        clip_scrolled("\tif a  b", 0, 20).chars().count(),
        "one cell per char, plus the end"
    );
    // Cut by the width: no end mark, the line goes on.
    assert_eq!(text(&glyph_text("a b c", 0, 3)), format!("a{SPACE}b"));
    // Scrolled: the marker, then the rest and its end.
    assert_eq!(
        text(&glyph_text("a b c", 2, 10)),
        format!("\u{ab}b{SPACE}c{EOL}")
    );

    let _guard = crate::live_settings::DIFF_VIEW_PREFS_TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let req = request(FileInsightKind::Content);
    let mut insight = FileInsight::loading(req.clone());
    insight.accept(
        &req,
        FileInsightPayload::Content(Blob {
            path: "f.txt".into(),
            source: BlobSource::WorkingTree,
            size: 0,
            image: None,
            content: BlobContent::Text {
                lines: vec!["x y".into()],
                crlf: false,
                final_newline: true,
            },
        }),
    );
    let mut prefs = crate::live_settings::DiffViewPrefs::const_default();
    let drawn = |insight: &FileInsight| text(&insight_rows(insight, 20, 5)[0].spans);
    crate::live_settings::install_diff_view_prefs(prefs);
    assert_eq!(drawn(&insight), "1 x y");
    prefs.whitespace_glyphs = true;
    crate::live_settings::install_diff_view_prefs(prefs);
    assert_eq!(drawn(&insight), format!("1 x{SPACE}y{EOL}"));
    assert_eq!(insight.copy_line().unwrap().1, "x y");
    crate::live_settings::install_diff_view_prefs(
        crate::live_settings::DiffViewPrefs::const_default(),
    );
}
