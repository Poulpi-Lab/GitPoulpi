//! The Log, the commit details, the Diff, Blame and File View against the terminal UI (the hand pass of
//! the TUI and the desktop side by side): default column widths that fit, the details as one box in the
//! TUI's order, the one bar over the commit column and the view, the column without the WIP and stash
//! rows, Blame at the commit it was opened on, a title-only Blame header, the Refs strip in sub-modes.
//! Every interactive item is driven with real pointer gestures.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gesture_common::*;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

fn linear() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("f.txt", "one\ntwo\n", "add f")
        .unwrap()
        .commit_file("f.txt", "one\nTWO\n", "edit f\n\nthe body of the edit")
        .unwrap()
        .commit_file("g.txt", "x\n", "add g")
        .unwrap()
        .build()
}

/// The Log, with the commit of `rev` selected and its details shown.
fn selected(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    rev: &str,
) -> (AnyWindowHandle, Entity<Workspace>) {
    let (window, ws) = open_log(cx, repo, 4);
    select(cx, &ws, oid(repo, rev));
    wait_until(cx, "the details", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_commit())
    });
    settle(cx, window);
    (window, ws)
}

/// A commit's file diff, opened by a click on its first changed file.
fn open_commit_diff(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) {
    let row = centre(cx, window, "cfiles-row-0");
    click_at(cx, window, row, NONE);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    settle(cx, window);
}

fn y_of(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> f32 {
    centre(cx, window, sel).y.as_f32()
}

fn x_of(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> f32 {
    centre(cx, window, sel).x.as_f32()
}

#[gpui_kit::test]
fn the_details_are_one_box_in_the_terminal_uis_order_with_one_parent_and_no_copy_links(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, ws) = selected(cx, &repo, "HEAD~1");
    // commit, the author with the parent on the right, the date, the counts, then the message box.
    let order = [
        "detail-commit",
        "detail-author",
        "detail-date",
        "detail-counts",
        "detail-message",
    ];
    let ys: Vec<f32> = order.iter().map(|s| y_of(cx, window, s)).collect();
    assert!(
        ys.windows(2).all(|w| w[0] < w[1]),
        "the details read top to bottom as {order:?}: {ys:?}"
    );
    // Not in the terminal UI's details: the Copy links, and the author's email.
    for gone in ["copy-sha", "copy-email", "copy-message"] {
        assert!(!drawn(cx, window, gone), "no `{gone}` link");
    }
    // The parent sits on the right of the author's line, in the pane's right half.
    assert!(drawn(cx, window, "detail-parent"));
    let (parent, message) = (
        x_of(cx, window, "detail-parent"),
        x_of(cx, window, "detail-message"),
    );
    assert!(
        parent > message,
        "parent {parent} is right of the middle {message}"
    );
    assert!(
        (y_of(cx, window, "detail-parent") - y_of(cx, window, "detail-author")).abs() < 4.0,
        "on the author's line"
    );
    // One bordered box holds the message: the summary and the description are inside it.
    let box_h = size_of(cx, window, "detail-message").height.as_f32();
    let summary_h = size_of(cx, window, "detail-summary").height.as_f32();
    let description_h = size_of(cx, window, "detail-description").height.as_f32();
    assert!(
        box_h > summary_h + description_h,
        "the box {box_h} wraps both parts ({summary_h} + {description_h}) and its padding"
    );
    let _ = ws;
}

#[gpui_kit::test]
fn a_merge_commit_names_only_its_first_parent_and_a_click_on_it_selects_that_commit(
    cx: &mut TestAppContext,
) {
    isolate_process_env();
    let repo = repo_with_side();
    repo.git(&["merge", "--no-ff", "-q", "-m", "merge side", "side"]);
    let (window, ws) = open_log(cx, &repo, 6);
    select(cx, &ws, oid(&repo, "HEAD"));
    wait_until(cx, "the details", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_commit())
    });
    settle(cx, window);
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shown_parents().len()),
        2,
        "the commit has two parents"
    );
    assert!(drawn(cx, window, "detail-parent"));
    // Only one is drawn: the first.
    let first = oid(&repo, "HEAD^1");
    let p = centre(cx, window, "detail-parent");
    click_at(cx, window, p, NONE);
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit()),
        Some(first),
        "the one parent named is the first"
    );
}

#[test]
fn the_message_is_set_in_the_reading_size_not_the_code_blocks_small_monospace() {
    let style = gitpoulpi_desktop::panels::right::message_style("Inter".into());
    let text = &style.code_block.text;
    assert_eq!(text.font_family.as_ref().map(|f| f.as_ref()), Some("Inter"));
    assert!(text.font_size.is_some(), "a size of its own");
}

#[gpui_kit::test]
fn the_one_bar_has_the_terminal_uis_segments_in_its_order_over_the_column_and_the_view(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, ws) = selected(cx, &repo, "HEAD~1");
    open_commit_diff(cx, window, &ws);
    let order = [
        "view-bar-file-view",
        "view-bar-diff-view",
        "view-bar-blame",
        "column-file",
        "column-all",
        "view-bar-edit",
        "view-bar-prev-hunk",
        "view-bar-next-hunk",
        "view-bar-mode-inline",
        "view-bar-mode-split",
        "view-bar-hunks",
        "view-bar-ws",
        "view-bar-wrap",
        "view-bar-map",
        "view-bar-encoding",
    ];
    let xs: Vec<f32> = order.iter().map(|s| x_of(cx, window, s)).collect();
    assert!(
        xs.windows(2).all(|w| w[0] < w[1]),
        "left to right as the terminal UI's bar {order:?}: {xs:?}"
    );
    // One row, above the commit column and above the view: nothing of it is inside the diff's header.
    let bar_y = y_of(cx, window, "view-bar-file-view");
    for sel in order {
        assert!(
            (y_of(cx, window, sel) - bar_y).abs() < 4.0,
            "{sel} is on the one row"
        );
    }
    assert!(
        bar_y < y_of(cx, window, "diff-title"),
        "the bar is above the view's own title"
    );
    // No second set in the view, no File History button, no file stepper.
    for gone in [
        "diff-bar-mode-inline",
        "diff-bar-prev-hunk",
        "diff-bar-file-view",
        "diff-bar-history",
    ] {
        assert!(!drawn(cx, window, gone), "`{gone}` is not drawn");
    }
    assert_eq!(ws.read_with(cx, |ws, cx| ws.lit_view_tab(cx)), Some("diff"));
}

#[gpui_kit::test]
fn the_tabs_move_between_the_diff_the_file_and_the_blame_of_the_same_commit(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    // An older commit than HEAD: the blame must be at it.
    let older = oid(&repo, "HEAD~1");
    let head = oid(&repo, "HEAD");
    assert_ne!(older, head);
    let (window, ws) = selected(cx, &repo, "HEAD~1");
    open_commit_diff(cx, window, &ws);
    let tab = |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.lit_view_tab(cx));
    let click = |cx: &mut TestAppContext, sel: &str| {
        let p = centre(cx, window, sel);
        click_at(cx, window, p, NONE);
    };
    // Blame: at the commit the diff is of.
    click(cx, "view-bar-blame");
    wait_until(cx, "the blame", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.insight_view()
                .is_some_and(|i| i.read(cx).blame_state().is_some())
        })
    });
    settle(cx, window);
    assert_eq!(tab(cx), Some("blame"));
    let at = ws.read_with(cx, |ws, cx| ws.insight_view().unwrap().read(cx).target().at);
    assert_eq!(at, older, "blamed at the selected commit, not HEAD");
    // The blame's header: its title only (path @ the commit), the close cross; no buttons of its own.
    assert!(drawn(cx, window, "insight-title"));
    assert!(drawn(cx, window, "insight-close"));
    for gone in [
        "blame-prev",
        "blame-next",
        "blame-narrow",
        "blame-wide",
        "blame-info",
        "blame-history",
        "insight-history",
    ] {
        assert!(!drawn(cx, window, gone), "`{gone}` is not in the header");
    }
    // The bar of a Blame: the tabs and the column selector, no Edit and no diff controls.
    for here in [
        "view-bar-file-view",
        "view-bar-diff-view",
        "view-bar-blame",
        "column-file",
        "column-all",
    ] {
        assert!(drawn(cx, window, here), "`{here}` on the Blame's bar");
    }
    for gone in [
        "view-bar-edit",
        "view-bar-mode-split",
        "view-bar-hunks",
        "view-bar-encoding",
    ] {
        assert!(
            !drawn(cx, window, gone),
            "`{gone}` is only over a Diff or File View"
        );
    }
    // File View: Edit appears, at the same commit.
    click(cx, "view-bar-file-view");
    wait_until(cx, "the file view", |cx| tab(cx) == Some("file"));
    settle(cx, window);
    assert!(drawn(cx, window, "view-bar-edit"), "Edit over a File View");
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.insight_view().unwrap().read(cx).target().at),
        older
    );
    // Diff View goes back to the diff under it.
    click(cx, "view-bar-diff-view");
    wait_until(cx, "the diff again", |cx| tab(cx) == Some("diff"));
    assert!(ws.read_with(cx, |ws, _| ws.diff_is_open()));
    // The close cross of a view goes back to the Log.
    click(cx, "view-bar-blame");
    wait_until(cx, "the blame again", |cx| tab(cx) == Some("blame"));
    settle(cx, window);
    let x = centre(cx, window, "insight-close");
    click_at(cx, window, x, NONE);
    assert!(ws.read_with(cx, |ws, cx| ws.insight_view().is_none()
        && ws.lit_view_tab(cx) != Some("blame")));
}

#[gpui_kit::test]
fn the_diff_view_tab_has_nowhere_to_go_when_the_file_was_opened_without_a_diff(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, ws) = selected(cx, &repo, "HEAD~1");
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.select_file("f.txt", gitpoulpi_desktop::ref_target::FileSide::Commit, cx)
        })
    });
    run(cx, window, "palette.file_view");
    wait_until(cx, "the file view", |cx| {
        ws.read_with(cx, |ws, cx| ws.lit_view_tab(cx)) == Some("file")
    });
    settle(cx, window);
    // A click on Diff View does nothing: there is no diff to go back to.
    let p = centre(cx, window, "view-bar-diff-view");
    click_at(cx, window, p, NONE);
    assert_eq!(ws.read_with(cx, |ws, cx| ws.lit_view_tab(cx)), Some("file"));
}

#[gpui_kit::test]
fn the_column_beside_a_diff_starts_at_the_first_commit_without_the_wip_and_stash_rows(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    // A stash, then new work: the Log has a WIP row and a stash row.
    std::fs::write(repo.root().join("g.txt"), "stashed\n").unwrap();
    repo.git(&["stash", "push", "-q", "-m", "set aside"]);
    std::fs::write(repo.root().join("g.txt"), "dirty\n").unwrap();
    let (window, ws) = open_log(cx, &repo, 5);
    wait_until(cx, "the WIP and stash rows", |cx| {
        ws.read_with(cx, |ws, cx| {
            let log = ws.log.read(cx);
            log.has_wip_row() && log.stash_row().is_some()
        })
    });
    let (wip, stash, first) = ws.read_with(cx, |ws, cx| {
        let log = ws.log.read(cx);
        (0, log.stash_row().unwrap(), log.commit_rows()[0])
    });
    select(cx, &ws, oid(&repo, "HEAD~1"));
    wait_until(cx, "the details", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_commit())
    });
    settle(cx, window);
    open_commit_diff(cx, window, &ws);
    assert!(
        !drawn(cx, window, &format!("log-row-{wip}")),
        "no WIP row in the column"
    );
    assert!(
        !drawn(cx, window, &format!("log-row-{stash}")),
        "no stash row in the column"
    );
    assert!(
        drawn(cx, window, &format!("log-row-{first}")),
        "the first row is the first commit"
    );
}

#[gpui_kit::test]
fn a_hidden_refs_pane_leaves_a_strip_in_a_sub_mode_and_a_click_on_it_brings_the_pane_back(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, ws) = selected(cx, &repo, "HEAD~1");
    assert!(ws.read_with(cx, |ws, _| ws.left_pane_shown()));
    assert!(
        !drawn(cx, window, "refs-strip"),
        "no strip while the pane is shown"
    );
    open_commit_diff(cx, window, &ws);
    // The diff takes the width: the pane collapsed by itself, and its strip is at the left edge.
    assert!(!ws.read_with(cx, |ws, _| ws.left_pane_shown()));
    assert!(drawn(cx, window, "refs-strip"), "the strip in the diff");
    let p = centre(cx, window, "refs-strip");
    click_at(cx, window, p, NONE);
    assert!(
        ws.read_with(cx, |ws, _| ws.left_pane_shown()),
        "a click on the strip reopens the pane"
    );
    assert!(
        !drawn(cx, window, "refs-strip"),
        "the strip goes with the pane's return"
    );
}

#[gpui_kit::test]
fn the_logs_date_and_sha_columns_fit_their_content_by_default(cx: &mut TestAppContext) {
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    settle(cx, window);
    let (date, sha) = cx
        .update_window(window, |_, w, cx| {
            ws.read(cx).log.read(cx).content_fit(w, cx)
        })
        .unwrap();
    let l = ws.read_with(cx, |ws, cx| ws.log.read(cx).column_layout());
    let f = gitpoulpi_desktop::zoom::live_factor();
    assert!(
        l.date_w + 0.5 >= date * f,
        "date {} fits {}",
        l.date_w,
        date * f
    );
    assert!(l.sha_w + 0.5 >= sha * f, "sha {} fits {}", l.sha_w, sha * f);
}

/// The date and the short id of every drawn row, shaped in the UI family at the one rem the cells inherit
/// (spelled out here, not through the code under test), fit inside their drawn cell's text area.
#[gpui_kit::test]
fn the_drawn_date_and_sha_text_fits_inside_its_cells_without_an_ellipsis(cx: &mut TestAppContext) {
    use gpui_kit::{Font, Hsla, TextRun, VisualTestContext};
    let repo = linear();
    let (window, ws) = open_log(cx, &repo, 4);
    settle(cx, window);
    let nodes = ws.read_with(cx, |ws, cx| ws.log.read(cx).node_texts(cx));
    assert!(!nodes.is_empty());
    let mut checked = 0;
    for (ix, (date, sha, author)) in nodes.iter().enumerate() {
        for (name, text) in [
            ("log-date-tip", date),
            ("log-sha-tip", sha),
            ("log-author-tip", author),
        ] {
            let id: &'static str = Box::leak(format!("{name}-{ix}").into_boxed_str());
            let Some(cell) = VisualTestContext::from_window(window, cx).debug_bounds(id) else {
                continue;
            };
            let (shaped, rem) = cx
                .update_window(window, |_, w, _| {
                    let rem = w.rem_size();
                    let run = TextRun {
                        len: text.len(),
                        font: Font {
                            family: gitpoulpi_desktop::fonts::UI_FAMILY.into(),
                            ..Font::default()
                        },
                        color: Hsla::default(),
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    (
                        w.text_system()
                            .shape_line(text.clone().into(), rem, &[run], None)
                            .width
                            .as_f32(),
                        rem.as_f32(),
                    )
                })
                .unwrap();
            // px_2 is half a rem per side.
            // The Author cell may also hold the 16 px picture and its gap.
            let avatar: &'static str =
                Box::leak(format!("log-avatar-author-{ix}").into_boxed_str());
            let has_picture = VisualTestContext::from_window(window, cx)
                .debug_bounds(avatar)
                .is_some();
            let picture = if name == "log-author-tip" && has_picture {
                22.0
            } else {
                0.0
            };
            let inner = cell.size.width.as_f32() - rem - picture;
            if name == "log-author-tip" {
                // The pane may squeeze Author when it is narrow (as the terminal UI's does); what the fit
                // must guarantee is that the preferred width holds the name, and that the drawn cell
                // does whenever the pane is not squeezing it.
                let f = gitpoulpi_desktop::zoom::live_factor();
                let pref = ws.read_with(cx, |ws, cx| ws.log.read(cx).column_prefs().author_w) * f;
                assert!(
                    pref - rem - picture >= shaped,
                    "author `{text}` needs {shaped} but the fitted width {pref} holds less"
                );
                let drawn = ws.read_with(cx, |ws, cx| ws.log.read(cx).column_layout().author_w);
                if drawn + 0.5 < pref {
                    continue;
                }
            }
            assert!(
                inner >= shaped,
                "{name} row {ix}: `{text}` needs {shaped} but the cell has {inner} inside its padding"
            );
            checked += 1;
        }
    }
    assert!(checked >= 4, "cells were drawn and checked: {checked}");
}

// -- leftovers: the Status pane's strip, the message's keyboard scroll --------------------------------------

#[gpui_kit::test]
fn a_hidden_status_pane_leaves_a_strip_at_the_right_edge_and_a_click_or_the_key_brings_it_back(
    cx: &mut TestAppContext,
) {
    let repo = linear();
    let (window, ws) = selected(cx, &repo, "HEAD~1");
    assert!(ws.read_with(cx, |ws, _| ws.right_pane_shown()));
    assert!(!drawn(cx, window, "status-strip"), "no strip while shown");
    // The pane's palette command (the key's twin) hides it: the strip is at the right edge.
    run(cx, window, "palette.toggle_status_pane_collapsed");
    assert!(!ws.read_with(cx, |ws, _| ws.right_pane_shown()));
    assert!(drawn(cx, window, "status-strip"), "the strip stands in");
    let strip = centre(cx, window, "status-strip");
    assert!(
        ws.read_with(cx, |ws, _| ws.left_pane_shown()),
        "the Refs pane is not the one hidden"
    );
    assert!(
        strip.x.as_f32() > 1000.0,
        "at the right edge, not the left: {strip:?}"
    );
    click_at(cx, window, strip, NONE);
    assert!(
        ws.read_with(cx, |ws, _| ws.right_pane_shown()),
        "a click on the strip reopens the pane"
    );
    assert!(!drawn(cx, window, "status-strip"));
    // And the key's twin both ways.
    run(cx, window, "palette.toggle_status_pane_collapsed");
    assert!(!ws.read_with(cx, |ws, _| ws.right_pane_shown()));
    run(cx, window, "palette.toggle_status_pane_collapsed");
    assert!(ws.read_with(cx, |ws, _| ws.right_pane_shown()));
}

#[gpui_kit::test]
fn the_message_scrolls_by_the_palette_commands_and_stops_at_its_ends(cx: &mut TestAppContext) {
    isolate_process_env();
    let long: String = (0..80).map(|i| format!("line {i}\n\n")).collect();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("f.txt", "one\n", &format!("a long one\n\n{long}"))
        .unwrap()
        .commit_file("g.txt", "x\n", "add g")
        .unwrap()
        .commit_file("h.txt", "x\n", "add h")
        .unwrap()
        .build();
    let (window, ws) = selected(cx, &repo, "HEAD~2");
    assert!(drawn(cx, window, "detail-message"));
    let scrolled =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.right.read(cx).message_scrolled());
    assert_eq!(scrolled(cx), 0.0);
    run(cx, window, "palette.scroll_commit_message_down");
    settle(cx, window);
    let one = scrolled(cx);
    assert!(one > 0.0, "down scrolled the message: {one}");
    run(cx, window, "palette.scroll_commit_message_down");
    settle(cx, window);
    assert!(scrolled(cx) > one, "and again");
    run(cx, window, "palette.scroll_commit_message_up");
    settle(cx, window);
    assert_eq!(scrolled(cx), one, "up came back one step");
    for _ in 0..200 {
        run(cx, window, "palette.scroll_commit_message_down");
    }
    settle(cx, window);
    let end = scrolled(cx);
    run(cx, window, "palette.scroll_commit_message_down");
    settle(cx, window);
    assert_eq!(scrolled(cx), end, "it stops at the end of the text");
    for _ in 0..200 {
        run(cx, window, "palette.scroll_commit_message_up");
    }
    settle(cx, window);
    assert_eq!(scrolled(cx), 0.0, "and at the top");
}
