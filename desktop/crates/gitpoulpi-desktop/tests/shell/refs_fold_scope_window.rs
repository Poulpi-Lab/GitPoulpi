//! "Collapse all" and "Expand all" of a Refs section's menu act on that section only (owner request 73):
//! LOCAL, REMOTE and TAGS each have folders here, the menu is opened with a real right click on a section
//! header and its row is clicked, and the other sections keep their folds. The palette rows keep the
//! terminal UI's meaning: the section the selection is in.

use crate::gesture_common::{bounds, click_at, right_click_at, settle};
use crate::refs_ops_common::*;

use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::refs::SectionKind;
use gitpoulpi_i18n::msg::tree_fold;
use gpui_kit::{AnyWindowHandle, Entity, Modifiers, Point, TestAppContext};

/// The fixture, with a folder in each of LOCAL (`feature/`), REMOTE (`origin/feature/`) and TAGS (`rel/`).
fn foldered() -> gitpoulpi_testkit::FixtureRepo {
    let repo = repo();
    repo.git(&["branch", "feature/a"]);
    repo.git(&["branch", "feature/b"]);
    repo.git(&["push", "origin", "feature/a", "feature/b"]);
    repo.git(&["tag", "rel/1"]);
    repo.git(&["tag", "rel/2"]);
    repo
}

fn rows(cx: &mut TestAppContext, ws: &Entity<Workspace>, kind: SectionKind) -> Vec<String> {
    ws.read_with(cx, |ws, cx| ws.refs.read(cx).row_labels(kind))
}

fn header_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    title: &str,
) -> Point<gpui_kit::Pixels> {
    let titles = ws.read_with(cx, |ws, cx| ws.refs.read(cx).section_titles());
    let i = titles
        .iter()
        .position(|t| t.starts_with(title))
        .unwrap_or_else(|| panic!("no {title} section in {titles:?}"));
    let b = bounds(cx, window, &format!("sec-head-{i}"));
    Point::new(b.left() + gpui_kit::px(60.0), b.center().y)
}

/// A right click on `title`'s header, then a click on the menu row labelled `row`.
fn menu_row(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    title: &str,
    row: &str,
) {
    let at = header_of(cx, window, ws, title);
    right_click_at(cx, window, at);
    settle(cx, window);
    let labels = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the section menu opened")
        .read_with(cx, |m, _| m.labels());
    let ix = labels
        .iter()
        .position(|l| l == row)
        .unwrap_or_else(|| panic!("no {row:?} in {labels:?}"));
    let at = bounds(cx, window, &format!("ref-menu-row-{ix}")).center();
    click_at(cx, window, at, Modifiers::default());
    settle(cx, window);
    assert!(
        ws.read_with(cx, |ws, _| ws.ref_menu().is_none()),
        "the row ran and closed the menu"
    );
}

fn opened(
    cx: &mut TestAppContext,
) -> (
    gitpoulpi_testkit::FixtureRepo,
    AnyWindowHandle,
    Entity<Workspace>,
) {
    let repo = foldered();
    let (window, ws) = open_waiting(cx, &repo, "feature");
    wait_until(cx, "the remote and tag folders", |cx| {
        rows(cx, &ws, SectionKind::Remote)
            .iter()
            .any(|l| l == "feature")
            && rows(cx, &ws, SectionKind::Tags).iter().any(|l| l == "rel")
    });
    settle(cx, window);
    (repo, window, ws)
}

#[gpui_kit::test]
fn collapse_all_on_remote_folds_remote_only(cx: &mut TestAppContext) {
    let (_repo, window, ws) = opened(cx);
    let local = rows(cx, &ws, SectionKind::Local);
    let remote = rows(cx, &ws, SectionKind::Remote);
    let tags = rows(cx, &ws, SectionKind::Tags);
    menu_row(cx, window, &ws, "REMOTE", tree_fold::COLLAPSE_ALL.get());
    let folded = rows(cx, &ws, SectionKind::Remote);
    assert!(
        folded.len() < remote.len(),
        "REMOTE's folders folded: {remote:?} -> {folded:?}"
    );
    assert_eq!(
        rows(cx, &ws, SectionKind::Local),
        local,
        "LOCAL kept its folds"
    );
    assert_eq!(
        rows(cx, &ws, SectionKind::Tags),
        tags,
        "TAGS kept its folds"
    );
}

#[gpui_kit::test]
fn expand_all_on_remote_unfolds_remote_only(cx: &mut TestAppContext) {
    let (_repo, window, ws) = opened(cx);
    let remote = rows(cx, &ws, SectionKind::Remote);
    // Every section folded, each from its own menu.
    for title in ["LOCAL", "REMOTE", "TAGS"] {
        menu_row(cx, window, &ws, title, tree_fold::COLLAPSE_ALL.get());
    }
    let local = rows(cx, &ws, SectionKind::Local);
    let tags = rows(cx, &ws, SectionKind::Tags);
    assert!(!local.iter().any(|l| l == "a"), "LOCAL folded: {local:?}");
    assert!(!tags.iter().any(|l| l == "1"), "TAGS folded: {tags:?}");
    menu_row(cx, window, &ws, "REMOTE", tree_fold::EXPAND_ALL.get());
    assert_eq!(
        rows(cx, &ws, SectionKind::Remote),
        remote,
        "REMOTE unfolded again"
    );
    assert_eq!(
        rows(cx, &ws, SectionKind::Local),
        local,
        "LOCAL stayed folded"
    );
    assert_eq!(rows(cx, &ws, SectionKind::Tags), tags, "TAGS stayed folded");
}

#[gpui_kit::test]
fn the_palette_rows_fold_the_section_of_the_selection(cx: &mut TestAppContext) {
    let (_repo, window, ws) = opened(cx);
    let before = rows(cx, &ws, SectionKind::Local);
    let remote = rows(cx, &ws, SectionKind::Remote);
    select(cx, &ws, local("topic"));
    run(cx, window, "refs.collapse_all");
    settle(cx, window);
    assert!(rows(cx, &ws, SectionKind::Local).len() < before.len());
    assert_eq!(rows(cx, &ws, SectionKind::Remote), remote);
    run(cx, window, "refs.expand_all");
    settle(cx, window);
    assert_eq!(rows(cx, &ws, SectionKind::Local), before);
}
