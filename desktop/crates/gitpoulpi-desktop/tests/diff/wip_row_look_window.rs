//! The Log's WIP row as it looks: its framed Message field and its Graph cell.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::{open, wait_until};
use gesture_common::*;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

type Opened = (AnyWindowHandle, Entity<gitpoulpi_desktop::app::Workspace>);

fn dirty() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "a changed\n").unwrap();
    repo
}

fn open_dirty(cx: &mut TestAppContext, repo: &FixtureRepo) -> Opened {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let opened = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    let ws = opened.1.clone();
    wait_until(cx, "the WIP row", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count() >= 2)
    });
    opened
}

fn type_text(cx: &mut TestAppContext, window: AnyWindowHandle, text: &str) {
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_input(text);
    v.run_until_parked();
}

fn drawn_text(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    sel: &str,
) -> gitpoulpi_desktop::weight::DrawnText {
    gitpoulpi_desktop::weight::forget();
    settle(cx, window);
    gitpoulpi_desktop::weight::drawn_text(sel)
        .unwrap_or_else(|| panic!("`{sel}` read no text style"))
}

/// The line box `line` (the text's glyphs centred in it, `glyph_h` tall) shows whole inside the frame
/// `field` (its 1 px border left out), centred in it.
fn assert_fits_centred(
    what: &str,
    line: gpui_kit::Bounds<gpui_kit::Pixels>,
    glyph_h: f32,
    field: gpui_kit::Bounds<gpui_kit::Pixels>,
) {
    let (top, bottom) = (
        f32::from(field.top()) + 1.0,
        f32::from(field.bottom()) - 1.0,
    );
    let mid = f32::from(line.center().y);
    let (g_top, g_bottom) = (mid - glyph_h / 2.0, mid + glyph_h / 2.0);
    assert!(
        g_top >= top - 0.01 && g_bottom <= bottom + 0.01,
        "{what}: the glyphs ({g_top}..{g_bottom}) show whole inside the frame ({top}..{bottom}); line {line:?}"
    );
    assert!(
        glyph_h <= f32::from(line.size.height) + 0.01,
        "{what}: the glyphs ({glyph_h}) fit their own line box {line:?}"
    );
    assert!(
        (mid - f32::from(field.center().y)).abs() <= 0.5,
        "{what}: the text is centred in the frame: line {line:?} in {field:?}"
    );
}

/// The WIP row's framed Message field reads the same at rest and while it is typed in: one family, size
/// and style (the placeholder only dimmed), its glyphs whole inside the frame and centred in it.
#[gpui_kit::test]
fn the_wip_field_has_one_font_at_rest_and_typed_in(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo);
    // At rest, the placeholder.
    let placeholder = drawn_text(cx, window, "log-wip-message");
    let field = bounds(cx, window, "log-wip-field");
    let line = bounds(cx, window, "log-wip-message");
    assert!(!placeholder.italic, "upright, as typed: {placeholder:?}");
    assert_fits_centred(
        "the placeholder at rest",
        line,
        placeholder.glyph_height,
        field,
    );
    // Typed in: the field's own text.
    let p = centre(cx, window, "log-wip-field");
    click_at(cx, window, p, commit_ops_common::NONE);
    settle(cx, window);
    let text = "abcdefgh";
    type_text(cx, window, text);
    settle(cx, window);
    let input = ws.read_with(cx, |ws, cx| ws.log.read(cx).wip_field_input());
    let (typed, line_h) = input.read_with(cx, |s, _| {
        (s.range_to_bounds(&(0..text.len())), s.line_height())
    });
    let typed = typed.expect("the typed text is laid out");
    let field = bounds(cx, window, "log-wip-field");
    assert_eq!(
        line_h.map(f32::from),
        Some(placeholder.line_height),
        "one line height"
    );
    assert_fits_centred("the typed text", typed, placeholder.glyph_height, field);
    // At rest again, the summary: the same text as wide as typed (the same size), in the same family,
    // size and style as the placeholder.
    commit_ops_common::press(cx, window, "escape");
    settle(cx, window);
    let summary = drawn_text(cx, window, "log-wip-message");
    assert_eq!(
        (
            &summary.family,
            summary.size,
            summary.italic,
            summary.line_height
        ),
        (
            &placeholder.family,
            placeholder.size,
            placeholder.italic,
            placeholder.line_height
        ),
        "the summary at rest and the placeholder"
    );
    let rest = bounds(cx, window, "log-wip-message");
    assert!(
        (f32::from(rest.size.width) - f32::from(typed.size.width)).abs() <= 0.5,
        "the same size at rest ({rest:?}) as typed in ({typed:?})"
    );
    let field = bounds(cx, window, "log-wip-field");
    assert_fits_centred("the summary at rest", rest, summary.glyph_height, field);
}
