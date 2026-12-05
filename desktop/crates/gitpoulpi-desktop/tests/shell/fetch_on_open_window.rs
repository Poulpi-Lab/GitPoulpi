//! "Fetch when a tab opens" (`general.fetch_on_tab_open`, on by default), as the terminal UI's window does
//! it: opening the window fetches the repository in the background, so a tag already on the remote is
//! shown as being there (↔, `TagWhere::Both`) in the Refs pane and on its Log pill, not as local only (⬆).
//! Off, nothing is fetched and the tag stays as git alone knows it.

use crate::refs_ops_common;

use gitpoulpi_core::domain::TagWhere;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_testkit::FixtureRepo;
use gpui_kit::{Entity, TestAppContext};
use refs_ops_common::*;

/// The Refs fixture with `v1` pushed to origin by plain git: nothing tells GitPoulpi the remote has it
/// until a fetch.
fn pushed_tag() -> FixtureRepo {
    let repo = repo();
    repo.git(&["push", "-q", "origin", "v1"]);
    repo
}

fn place(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<TagWhere> {
    ws.read_with(cx, |ws, cx| {
        ws.refs.read(cx).snapshot().tag_place("v1").place
    })
}

#[gpui_kit::test]
fn opening_the_tab_fetches_and_a_tag_on_the_remote_shows_as_there(cx: &mut TestAppContext) {
    let repo = pushed_tag();
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (_window, ws) = open_in(cx, &repo, prefs.path());
    std::mem::forget(prefs);
    wait_until(cx, "the fetch to tell where v1 lives", |cx| {
        place(cx, &ws) == Some(TagWhere::Both)
    });
    // The Log's pill of the tagged commit carries the same marker.
    let head = repo.git(&["rev-parse", "v1^{commit}"]);
    let oid = gitpoulpi_core::domain::Oid::from_hex(head.trim()).unwrap();
    wait_until(cx, "the Log's pill", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.log
                .read(cx)
                .pills_of(oid)
                .iter()
                .any(|p| p.name == "v1" && p.tag_where == Some(TagWhere::Both))
        })
    });
}

#[gpui_kit::test]
fn with_fetch_on_tab_open_off_nothing_is_fetched(cx: &mut TestAppContext) {
    let repo = pushed_tag();
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    std::fs::write(
        prefs.path().join("config.toml"),
        "[general]\nfetch_on_tab_open = false\n",
    )
    .unwrap();
    let (_window, ws) = open_in(cx, &repo, prefs.path());
    std::mem::forget(prefs);
    wait_until(cx, "the tags", |cx| place(cx, &ws).is_some());
    // Long enough for a fetch of a local bare remote to have landed.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while std::time::Instant::now() < until {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(place(cx, &ws), Some(TagWhere::Local));
}
