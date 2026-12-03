//! The file lists' view choices persist per repository across a restart:
//! Path / Tree of the working changes and of a commit's files, the commit
//! list's sort order and "View all files" (`file_views`). Real binary, temp
//! config dir, a fixture repo.

mod common;

use std::time::Duration;

use gitpoulpi_testkit::FixtureRepoBuilder;
use xtask::pty::Terminal;

const STEP: Duration = Duration::from_secs(30);

fn exit(mut term: Terminal) {
    term.send_keys("q").unwrap();
    for _ in 0..100 {
        if term.exited() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = term.stop();
}

fn launch(repo: &std::path::Path, config: &std::path::Path) -> Terminal {
    common::launch(repo)
        .implicit_session()
        .config_dir(config)
        .no_exit_pause()
        .size(160, 44)
        .ready("head-commit")
        .spawn()
}

/// Clicks the first on-screen `needle`.
fn click_text(term: &mut Terminal, needle: &str) {
    let (c, r) = term
        .wait_for_text(needle, STEP)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.click(c + 1, r).unwrap();
}

fn wait(term: &Terminal, what: &str, ok: impl Fn(&xtask::pty::Screen) -> bool) {
    term.wait_for(what, STEP, ok)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
}

/// The WIP row (the working changes in the right pane). With View all
/// files on (one toggle for the WIP row and the commits) the pane lists
/// HEAD's whole tree under its "1 file change" title.
fn show_wip(term: &mut Terminal) {
    click_text(term, "\u{25CC}");
    wait(term, "the working changes", |s| {
        s.contains("1 file change on")
    });
}

/// The HEAD commit's files.
fn show_head(term: &mut Terminal) {
    click_text(term, "head-commit");
    wait(term, "the commit files", |s| {
        s.contains("View all files") && !s.contains("1 file change on")
    });
}

#[test]
fn path_tree_sort_and_view_all_survive_a_restart() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("alpha/a.txt", "a\n", "base")
        .unwrap()
        .commit_file("beta/b.txt", "b\n", "head-commit")
        .unwrap()
        .build();
    // A change under a folder: the Unstaged list is `alpha/` + `a.txt` as a
    // Tree, `alpha/a.txt` as Paths.
    std::fs::write(repo.root().join("alpha/a.txt"), "changed\n").unwrap();
    let config = tempfile::tempdir().unwrap();

    let mut term = launch(repo.root(), config.path());
    // The commit's list: Tree (the default is Path), Z-A, View all files.
    show_head(&mut term);
    wait(&term, "the default Path list, A-Z", |s| {
        s.contains("beta/b.txt") && s.contains("A\u{2193}Z")
    });
    click_text(&mut term, "Tree [m]");
    wait(&term, "the commit tree", |s| s.contains("\u{25BE} beta/"));
    click_text(&mut term, "A\u{2193}Z");
    wait(&term, "sorted Z-A", |s| s.contains("Z\u{2193}A"));
    click_text(&mut term, "[ ] View all files");
    wait(&term, "every file of the commit", |s| {
        s.contains("[x] View all files") && s.contains("\u{25BE} alpha/")
    });
    // The working changes: Path (the default is Tree).
    show_wip(&mut term);
    wait(&term, "the default Tree list", |s| {
        s.contains("\u{25BE} alpha/")
    });
    click_text(&mut term, "Path ");
    wait(&term, "the Path list", |s| {
        s.contains("alpha/a.txt") && !s.contains("\u{25BE} alpha/")
    });
    assert!(
        term.screen().contains("beta/b.txt"),
        "View all files is shared with the WIP row\n{}",
        term.text()
    );
    // Let the tick persist the choices.
    std::thread::sleep(Duration::from_millis(600));
    exit(term);

    let mut term = launch(repo.root(), config.path());
    show_wip(&mut term);
    wait(&term, "the working changes still as Paths", |s| {
        s.contains("alpha/a.txt") && !s.contains("\u{25BE} alpha/")
    });
    show_head(&mut term);
    wait(&term, "the commit list still Tree, Z-A, every file", |s| {
        s.contains("\u{25BE} beta/")
            && s.contains("\u{25BE} alpha/")
            && s.contains("Z\u{2193}A")
            && s.contains("[x] View all files")
    });
    exit(term);
}
