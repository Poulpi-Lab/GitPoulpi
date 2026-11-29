//! Headless tests of the small palette commands (`commands/small_ops.rs`) on the real main window, with a
//! fixture repository, a local bare remote and a temporary config directory.

mod refs_ops_common;

use gitpoulpi_core::domain::Oid;
use refs_ops_common::*;

/// A commit that changes two files, shown in the Log.
fn two_file_commit(cx: &mut gpui_kit::TestAppContext) -> (gpui_kit::AnyWindowHandle, Opened) {
    let repo = repo();
    std::fs::write(repo.root().join("b.txt"), "b\n").unwrap();
    std::fs::write(repo.root().join("c.txt"), "c\n").unwrap();
    repo.git(&["add", "b.txt", "c.txt"]);
    repo.git(&["commit", "-q", "-m", "two files"]);
    let head = Oid::from_hex(repo.git(&["rev-parse", "HEAD"]).trim()).unwrap();
    let opened = open(cx, &repo);
    std::mem::forget(repo);
    let (window, ws) = opened.clone();
    wait_until(cx, "the commit in the Log", |cx| {
        ws.update(cx, |ws, cx| {
            ws.log.update(cx, |l, cx| l.select_oid(head, cx));
            ws.log.read(cx).selected_commit() == Some(head)
        })
    });
    wait_until(cx, "its files", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).commit_file_paths().len() == 2
        })
    });
    (window, opened)
}

#[gpui_kit::test]
fn the_palette_sorts_the_commit_files_a_to_z_and_back(cx: &mut gpui_kit::TestAppContext) {
    let (window, (_, ws)) = two_file_commit(cx);
    let paths = |cx: &mut gpui_kit::TestAppContext| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_file_paths())
    };
    assert_eq!(paths(cx), ["b.txt", "c.txt"], "A to Z by default");
    run(cx, window, "palette.toggle_commit_file_sort");
    assert_eq!(paths(cx), ["c.txt", "b.txt"]);
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::input::FILES_SORTED_DESC.get()
    );
    run(cx, window, "palette.toggle_commit_file_sort");
    assert_eq!(paths(cx), ["b.txt", "c.txt"]);
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::input::FILES_SORTED_ASC.get()
    );
}
