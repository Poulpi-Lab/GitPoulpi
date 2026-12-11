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

/// Where row `row`'s band starts in its Graph cell (the node's centre, window x) and the cell.
fn node_centre(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<gitpoulpi_desktop::app::Workspace>,
    row: usize,
) -> (f32, gpui_kit::Bounds<gpui_kit::Pixels>) {
    let graph = bounds(cx, window, &format!("log-graph-{row}"));
    let x = ws
        .read_with(cx, |ws, cx| ws.log.read(cx).row_graphic(row))
        .and_then(|g| g.node_x())
        .expect("the row has a node");
    (f32::from(graph.left()) + x, graph)
}

/// The fills in `colours` the last frame painted over row `row`'s Graph cell left of `x`.
fn painted_left_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    graph: gpui_kit::Bounds<gpui_kit::Pixels>,
    x: f32,
    colours: &[gpui_kit::Hsla],
) -> Vec<Painted> {
    let left = gpui_kit::Bounds::new(
        graph.origin,
        gpui_kit::size(
            gpui_kit::px(x) - graph.left() - gpui_kit::px(0.5),
            graph.size.height,
        ),
    );
    fills(cx, window)
        .into_iter()
        .filter(|p| colours.contains(&p.color) && p.bounds.intersects(&left))
        .collect()
}

/// Whether a fill in `colour` covers the whole height of `graph` from `x` to its right edge.
fn band_from(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    graph: gpui_kit::Bounds<gpui_kit::Pixels>,
    x: f32,
    colour: gpui_kit::Hsla,
) -> bool {
    fills(cx, window).iter().any(|p| {
        p.color == colour
            && f32::from(p.bounds.left()) <= x + 0.5
            && p.bounds.right() >= graph.right() - gpui_kit::px(0.5)
            && p.bounds.top() <= graph.top()
            && p.bounds.bottom() >= graph.bottom()
    })
}

/// The selected or hovered row's band in the Graph column starts at the row's node centre (the WIP row's
/// dashed circle as a commit's circle), as the row tint does, like a tab running right from it: the lanes
/// left of the node keep the plain background. The rest of the row is highlighted as before.
#[gpui_kit::test]
fn the_row_band_starts_at_the_node_in_the_graph_column(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo);
    commit_ops_common::run(cx, window, "palette.toggle_graph_row_tints");
    settle(cx, window);
    let skin = window_skin(cx);
    let band = ws
        .read_with(cx, |ws, cx| ws.log.read(cx).row_band(0, cx))
        .expect("the WIP row is tinted")
        .band;
    let highlight = [skin.selection, skin.hover];
    // The WIP row, selected.
    assert_eq!(ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_row()), 0);
    let (x, graph) = node_centre(cx, window, &ws, 0);
    let edge = node_centre(cx, window, &ws, 0).0;
    assert!(x > f32::from(graph.left()) + 1.0, "{x} in {graph:?}");
    let over = painted_left_of(cx, window, graph, x, &[band]);
    assert!(
        over.is_empty(),
        "no tint left of the WIP circle's centre ({x}): {over:?}"
    );
    let over = painted_left_of(cx, window, graph, edge, &highlight);
    assert!(
        over.is_empty(),
        "nothing highlights the WIP row's Graph cell left of its circle's centre ({edge}): {over:?}"
    );
    assert!(
        band_from(cx, window, graph, edge, skin.selection),
        "the selection runs from the circle's centre to the column's edge"
    );
    let message = bounds(cx, window, "log-wip-message-cell");
    assert!(
        fills(cx, window).iter().any(|p| p.color == skin.selection
            && p.bounds.left() <= message.left()
            && p.bounds.right() >= message.right()),
        "the Message cell is still highlighted"
    );
    // A commit row, selected, and the WIP row hovered.
    commit_ops_common::run(cx, window, "palette.focus_log");
    commit_ops_common::press(cx, window, "down");
    settle(cx, window);
    assert_eq!(ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_row()), 1);
    let (_, graph1) = node_centre(cx, window, &ws, 1);
    let edge1 = node_centre(cx, window, &ws, 1).0;
    let over = painted_left_of(cx, window, graph1, edge1, &highlight);
    assert!(
        over.is_empty(),
        "nothing highlights a selected commit row's Graph cell left of its circle's centre ({edge1}): {over:?}"
    );
    assert!(band_from(cx, window, graph1, edge1, skin.selection));
    let p = centre(cx, window, "log-wip-message-cell");
    hover_at(cx, window, p);
    settle(cx, window);
    let over = painted_left_of(cx, window, graph, edge, &highlight);
    assert!(
        over.is_empty(),
        "nothing highlights the hovered WIP row's Graph cell left of its circle's centre ({edge}): {over:?}"
    );
    assert!(
        band_from(cx, window, graph, edge, skin.hover),
        "the hover runs from the circle's centre to the column's edge"
    );
}

/// The columns' x ranges in the window, by header (`log-head-{i}`, in the shown order), cut to row `row`'s
/// height.
fn column_cells(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    row: usize,
    heads: std::ops::Range<usize>,
) -> Vec<gpui_kit::Bounds<gpui_kit::Pixels>> {
    let r = bounds(cx, window, &format!("log-row-{row}"));
    heads
        .map(|i| {
            let h = bounds(cx, window, &format!("log-head-{i}"));
            gpui_kit::Bounds::new(
                gpui_kit::point(h.left(), r.top()),
                gpui_kit::size(h.size.width, r.size.height),
            )
        })
        .collect()
}

/// The selection and the hover never paint the Ref column: it keeps the plain background beside the
/// pills, while the Message, Author, Date and SHA cells are highlighted across their whole width. The
/// default order is Ref, Graph, Message, Author, Date, SHA (headers 0 to 5).
#[gpui_kit::test]
fn the_selection_and_the_hover_leave_the_ref_column_plain(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo);
    let skin = window_skin(cx);
    commit_ops_common::run(cx, window, "palette.focus_log");
    commit_ops_common::press(cx, window, "down");
    settle(cx, window);
    let sel = ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_row());
    assert_eq!(sel, 1, "a commit row (with the main pill) is selected");
    let hovered = 0;
    let p = centre(cx, window, "log-wip-message-cell");
    hover_at(cx, window, p);
    settle(cx, window);
    let painted = fills(cx, window);
    for (row, colour, what) in [
        (sel, skin.selection, "selection"),
        (hovered, skin.hover, "hover"),
    ] {
        let cells = column_cells(cx, window, row, 0..6);
        let over: Vec<_> = painted
            .iter()
            .filter(|f| f.color == colour && f.bounds.intersects(&cells[0]))
            .collect();
        assert!(
            over.is_empty(),
            "the {what} paints the Ref column of row {row}: {over:?}"
        );
        for (i, cell) in cells.iter().enumerate().skip(2) {
            assert!(
                painted.iter().any(|f| f.color == colour
                    && f.bounds.left() <= cell.left() + gpui_kit::px(0.5)
                    && f.bounds.right() >= cell.right() - gpui_kit::px(0.5)
                    && f.bounds.intersects(cell)),
                "the {what} covers column {i} of row {row}"
            );
        }
    }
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
/// and style (the placeholder only dimmed), its glyphs whole inside the frame and centred in it, starting
/// at the same x, in a frame of the same size (nothing jumps when the field takes the keyboard).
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
    // Short enough that the field never scrolls it (the caret's margin past the end stays in view).
    let text = "abcd";
    type_text(cx, window, text);
    settle(cx, window);
    let input = ws.read_with(cx, |ws, cx| ws.log.read(cx).wip_field_input());
    let (typed, line_h) = input.read_with(cx, |s, _| {
        (s.range_to_bounds(&(0..text.len())), s.line_height())
    });
    let typed = typed.expect("the typed text is laid out");
    let field_at_rest = field;
    let field = bounds(cx, window, "log-wip-field");
    assert_eq!(field, field_at_rest, "the frame keeps its size and place");
    assert!(
        (f32::from(typed.left()) - f32::from(line.left())).abs() <= 0.5,
        "the text starts at the same x typed in ({typed:?}) as at rest ({line:?})"
    );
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
    assert!(
        (f32::from(rest.left()) - f32::from(typed.left())).abs() <= 0.5,
        "the summary at rest ({rest:?}) starts where it was typed ({typed:?})"
    );
    let field = bounds(cx, window, "log-wip-field");
    assert_eq!(field, field_at_rest, "the frame keeps its size and place");
    assert_fits_centred("the summary at rest", rest, summary.glyph_height, field);
}
