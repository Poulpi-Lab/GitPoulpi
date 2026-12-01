//! A click on a file in "View all files" opens the file's content, and the
//! commit column's default `File` list (the file's own commits) must keep that
//! mode: the File View with the History list beside it, not the diff.

mod common;

use std::time::Duration;

use gitpoulpi_testkit::FixtureRepoBuilder;

const STEP: Duration = Duration::from_secs(30);

#[test]
fn a_click_on_a_file_in_view_all_files_keeps_the_file_view_beside_the_file_list() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("other.txt", "unchanged text\n", "add other")
        .unwrap()
        .commit_file("note.txt", "first\n", "add the note")
        .unwrap()
        .commit_file("note.txt", "second line\n", "touch the note")
        .unwrap()
        .build();
    let (mut term, _config) = common::launch(repo.root())
        .session("pty-view-all-files-mode")
        .size(180, 45)
        .no_exit_pause()
        .ready_when("the commit detail of HEAD", |s| {
            s.contains("View all files") && s.contains("note.txt")
        })
        .mouse_capture()
        .start();
    let (c, r) = term.wait_for_text("View all files", STEP).unwrap();
    term.click(c + 6, r).unwrap();
    let (fc, fr) = term
        .wait_for_text("other.txt", STEP)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.click(fc, fr).unwrap();
    // The content, with the file's own commits listed beside it.
    term.wait_for("the File View beside the File list", STEP, |s| {
        s.contains("File View - other.txt @")
            && s.contains("unchanged text")
            && s.contains("add other")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(
        !term.text().contains("Diff View - other.txt"),
        "the diff must not replace the content:\n{}",
        term.text()
    );
    let _ = term.stop();
}
