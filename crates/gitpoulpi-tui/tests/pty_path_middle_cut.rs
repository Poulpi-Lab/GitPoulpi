//! A path that does not fit its row is cut in the middle of its directories,
//! so the file name stays visible (the commit's Changed files, Path mode).

mod common;

use std::time::Duration;

use gitpoulpi_testkit::FixtureRepoBuilder;

const STEP: Duration = Duration::from_secs(30);

const LONG: &str =
    "desktop/crates/gitpoulpi-desktop/src/app/widgets/panels/changes/commit_row_view.rs";

/// Falsified: cutting the label at its end instead (the old behaviour) hides
/// `commit_row_view.rs` and the wait for it times out.
#[test]
fn a_long_path_in_a_narrow_changed_files_list_keeps_its_file_name() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file(LONG, "fn main() {}\n", "add the long path")
        .unwrap()
        .build();
    let (term, _config) = common::launch(repo.root())
        .session("pty-path-middle-cut")
        .size(100, 32)
        .no_exit_pause()
        .ready_when("the commit detail of HEAD", |s| {
            s.contains("Changed files (1)")
        })
        .mouse_capture()
        .start();
    let screen = term
        .wait_for("the cut path with its file name", STEP, |s| {
            s.contains("commit_row_view.rs")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let (_, row) = screen.find("commit_row_view.rs").unwrap();
    let line = screen.line(row);
    assert!(line.contains("\u{2026}/commit_row_view.rs"), "{line:?}");
    assert!(
        line.contains("desktop/"),
        "the leading directories stay: {line:?}"
    );
    assert!(
        !line.contains(LONG),
        "the whole path cannot fit this pane: {line:?}"
    );
    // The name is drawn in a different colour than the directories (muted),
    // and not bold.
    let (name_col, _) = screen.find("commit_row_view.rs").unwrap();
    let (dir_col, _) = screen.find("desktop/").unwrap();
    let name = screen.cell(name_col, row).unwrap();
    let dir = screen.cell(dir_col, row).unwrap();
    assert_ne!(name.fg, dir.fg, "the directory is muted, the name is not");
    assert!(!name.bold && !dir.bold);
    let _ = term.stop();
}
