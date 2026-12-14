//! Clicking a commit's files while their File History is still read: the window follows every click on
//! the very next frame, whatever is loading. A second click on the same file goes back to the Log, a
//! quick A -> B -> C ends on C whatever order the reads answer in, and a file opened again is served from
//! the shared cache (`gitpoulpi_link::file_history_cache`) with no new read. The reads are held on
//! purpose with the desktop's test gate (`daemon::file_history::gate`, by file name: every test here uses
//! names of its own, so the tests of this binary never hold each other's reads).

use crate::commit_ops_common::*;
use crate::gesture_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::daemon::file_history::gate;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Entity, MouseButton, MouseDownEvent, MouseUpEvent,
    PlatformInput, TestAppContext, VisualTestContext,
};
use std::time::{Duration, Instant};

/// `files` added, then all edited in the head commit: each has a History of two commits.
fn repo(files: &[&str]) -> FixtureRepo {
    isolate_process_env();
    let mut b = FixtureRepoBuilder::new().unwrap().with_initial().unwrap();
    for f in files {
        b = b
            .commit_file(f, &format!("{f} one\n"), &format!("add {f}"))
            .unwrap();
    }
    let repo = b.build();
    for f in files {
        std::fs::write(repo.root().join(f), format!("{f} one\n{f} two\n")).unwrap();
    }
    repo.git(&["commit", "-q", "-am", "edit all"]);
    repo
}

fn open_head(cx: &mut TestAppContext, repo: &FixtureRepo, rows: usize) -> Opened {
    let (window, ws) = open_log(cx, repo, rows);
    select(cx, &ws, oid_of_head(repo));
    wait_until(cx, "the commit's files", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).shows_commit() && !ws.right.read(cx).commit_file_paths().is_empty()
        })
    });
    settle(cx, window);
    (window, ws)
}

/// Draws exactly one frame, as the window does after an input event.
fn one_frame(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.update_window(window, |_, w, cx| {
        w.refresh();
        w.draw(cx).clear(cx);
    })
    .unwrap();
}

/// A real click on `path`'s row of the commit's files, then one frame; what that frame drew.
fn click_file(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    path: &str,
) -> &'static str {
    // A click within the double-click time of the last one on the list would be a double click.
    cx.executor().advance_clock(Duration::from_secs(2));
    let ix = ws
        .read_with(cx, |ws, cx| {
            ws.right
                .read(cx)
                .commit_file_paths()
                .iter()
                .position(|p| p == path)
        })
        .unwrap_or_else(|| panic!("{path} is in the commit's files"));
    let row = centre(cx, window, &format!("cfiles-row-{ix}"));
    ws.read_with(cx, |ws, _| ws.take_drawn_views());
    click_at(cx, window, row, NONE);
    one_frame(cx, window);
    let frames = ws.read_with(cx, |ws, _| ws.take_drawn_views());
    frames.last().map(|f| f.0).unwrap_or("none")
}

/// The History open now: its file, how many rows it has, the file of each row.
fn history(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<(String, Vec<String>)> {
    ws.read_with(cx, |ws, cx| {
        ws.history_view().map(|h| {
            let m = h.read(cx).model();
            (
                m.path.to_string_lossy().into_owned(),
                m.entries
                    .iter()
                    .map(|e| e.path.to_string_lossy().into_owned())
                    .collect(),
            )
        })
    })
}

fn diff_path(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<String> {
    ws.read_with(cx, |ws, cx| {
        ws.diff
            .read(cx)
            .current_path()
            .map(|p| p.to_string_lossy().into_owned())
    })
}

/// A second click on the file whose History is still read goes back to the Log on the very next frame,
/// and the read answering afterwards does not bring the History back.
///
/// Falsified: the toggle asks for the History's cursor row as before (`h.model().current()`), which does
/// not exist while the first page is read: the click left the History on screen (red: "file_history"),
/// the owner's report.
#[gpui_kit::test]
fn a_second_click_on_the_file_returns_to_the_log_while_its_history_loads(cx: &mut TestAppContext) {
    let repo = repo(&["toggle-a.txt", "toggle-b.txt"]);
    let (window, ws) = open_head(cx, &repo, 4);
    gate::hold("toggle-a.txt");
    assert_eq!(click_file(cx, window, &ws, "toggle-a.txt"), "file_history");
    let loading = ws.read_with(cx, |ws, cx| {
        ws.history_view().map(|h| {
            (
                h.read(cx).model().loading(),
                h.read(cx).model().entries.len(),
            )
        })
    });
    assert_eq!(
        loading,
        Some((true, 0)),
        "the History's rows are still read"
    );
    assert_eq!(
        diff_path(cx, &ws).as_deref(),
        Some("toggle-a.txt"),
        "the file's diff shows at once"
    );

    let drawn = click_file(cx, window, &ws, "toggle-a.txt");
    assert_eq!(drawn, "log", "the next frame is the Log");
    assert!(ws.read_with(cx, |ws, _| ws.history_view().is_none()
        && !ws.diff_is_open()));

    gate::release("toggle-a.txt");
    settle(cx, window);
    std::thread::sleep(Duration::from_millis(100));
    settle(cx, window);
    assert!(
        ws.read_with(cx, |ws, _| ws.history_view().is_none()
            && !ws.diff_is_open()),
        "the late answer does not reopen anything"
    );
}

/// Clicking A, B then C quickly shows each file's diff (and its History, rows still read) on the next frame;
/// A's and B's reads answering while C's is still on its way never show, and C ends with C's rows alone.
///
/// Falsified: a page answer taken by whichever History is open when it lands, with no generation and its
/// own request's key ignored: A's rows showed in C's History (red).
#[gpui_kit::test]
fn switching_a_b_c_quickly_ends_on_c_and_late_answers_never_show(cx: &mut TestAppContext) {
    let files = ["switch-a.txt", "switch-b.txt", "switch-c.txt"];
    let repo = repo(&files);
    let (window, ws) = open_head(cx, &repo, 5);
    for f in files {
        gate::hold(f);
    }
    for f in files {
        assert_eq!(click_file(cx, window, &ws, f), "file_history", "{f}");
        assert_eq!(
            diff_path(cx, &ws).as_deref(),
            Some(f),
            "{f}'s diff on the next frame"
        );
        assert_eq!(
            history(cx, &ws).map(|h| h.0).as_deref(),
            Some(f),
            "{f}'s History"
        );
    }
    // A's and B's answers come in first, while C's is still read: neither shows.
    gate::release("switch-a.txt");
    gate::release("switch-b.txt");
    late(cx, window);
    assert_eq!(
        history(cx, &ws),
        Some(("switch-c.txt".to_string(), vec![])),
        "C's History, its rows still read"
    );
    gate::release("switch-c.txt");
    wait_until(cx, "C's rows", |cx| {
        history(cx, &ws).is_some_and(|(_, rows)| !rows.is_empty())
    });
    late(cx, window);
    let (path, rows) = history(cx, &ws).expect("C's History is open");
    assert_eq!(path, "switch-c.txt");
    assert_eq!(rows, vec!["switch-c.txt".to_string(); 2], "C's rows alone");
    assert_eq!(diff_path(cx, &ws).as_deref(), Some("switch-c.txt"));
}

/// A file's History opened again is served from the cache: its rows are on the first frame and no page is
/// asked of the daemon.
///
/// Falsified: the History asks the daemon without looking in the cache (red: a second read, no rows on
/// the first frame).
#[gpui_kit::test]
fn reopening_a_file_is_served_from_the_cache_with_no_new_read(cx: &mut TestAppContext) {
    let repo = repo(&["cache-a.txt", "cache-b.txt"]);
    let (window, ws) = open_head(cx, &repo, 4);
    click_file(cx, window, &ws, "cache-a.txt");
    wait_until(cx, "A's rows", |cx| {
        history(cx, &ws).is_some_and(|(_, rows)| rows.len() == 2)
    });
    let sent = gate::sent("cache-a.txt");
    assert_eq!(sent, 1, "one page read");
    // Back to the Log, then A once more.
    assert_eq!(click_file(cx, window, &ws, "cache-a.txt"), "log");
    gate::hold("cache-a.txt");
    assert_eq!(click_file(cx, window, &ws, "cache-a.txt"), "file_history");
    let rows = history(cx, &ws).map(|(_, rows)| rows.len());
    gate::release("cache-a.txt");
    assert_eq!(rows, Some(2), "the rows are on the first frame");
    assert_eq!(gate::sent("cache-a.txt"), sent, "no new history read");
}

/// The cache follows the refs: once a commit moves HEAD, the same file's History is read again.
///
/// Falsified: the link's refresher no longer forgets the repository's pages (red: no second read).
#[gpui_kit::test]
fn a_moved_head_reads_the_history_again(cx: &mut TestAppContext) {
    let repo = repo(&["moved-a.txt", "moved-b.txt"]);
    let (window, ws) = open_head(cx, &repo, 4);
    let head = oid_of_head(&repo);
    click_file(cx, window, &ws, "moved-a.txt");
    wait_until(cx, "A's rows", |cx| {
        history(cx, &ws).is_some_and(|(_, rows)| rows.len() == 2)
    });
    assert_eq!(click_file(cx, window, &ws, "moved-a.txt"), "log");
    let sent = gate::sent("moved-a.txt");
    // Another program commits: the refresh sees HEAD move.
    std::fs::write(repo.root().join("moved-b.txt"), "moved-b three\n").unwrap();
    repo.git(&["commit", "-q", "-am", "elsewhere"]);
    wait_until(cx, "the new commit in the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 5
    });
    select(cx, &ws, head);
    settle(cx, window);
    click_file(cx, window, &ws, "moved-a.txt");
    wait_until(cx, "A's rows again", |cx| {
        history(cx, &ws).is_some_and(|(_, rows)| rows.len() == 2)
    });
    assert_eq!(gate::sent("moved-a.txt"), sent + 1, "read again");
}

// -- the status lists ------------------------------------------------------------------------------------

/// Lets late answers land: a few frames over 300 ms.
fn late(cx: &mut TestAppContext, window: AnyWindowHandle) {
    let until = Instant::now() + Duration::from_millis(300);
    while Instant::now() < until {
        settle(cx, window);
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A real click on `path`'s row of the Unstaged list, then one frame; what that frame drew.
fn click_unstaged(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    path: &str,
) -> &'static str {
    cx.executor().advance_clock(Duration::from_secs(2));
    let ix = ws
        .read_with(cx, |ws, cx| {
            ws.right
                .read(cx)
                .row_paths(StatusSection::Unstaged)
                .iter()
                .position(|p| p == path)
        })
        .unwrap_or_else(|| panic!("{path} is unstaged"));
    let row = centre(cx, window, &format!("wip-row-ufiles-{ix}"));
    ws.read_with(cx, |ws, _| ws.take_drawn_views());
    click_at(cx, window, row, NONE);
    one_frame(cx, window);
    let frames = ws.read_with(cx, |ws, _| ws.take_drawn_views());
    frames.last().map(|f| f.0).unwrap_or("none")
}

/// The Status lists read the working diff for each click: a second click on the file whose diff is still
/// read opens nothing (the Log stays), and a file clicked while the one before it is still read keeps its
/// diff when that late answer comes in.
///
/// Falsified: each read's answer opened its file whenever it came (no generation, no cancel): the second
/// click opened the file anyway, and the late answer replaced the file clicked after it (red).
#[gpui_kit::test]
fn a_late_working_diff_never_replaces_the_status_file_clicked_after_it(cx: &mut TestAppContext) {
    let repo = repo(&["status-a.txt", "status-b.txt"]);
    for f in ["status-a.txt", "status-b.txt"] {
        std::fs::write(repo.root().join(f), format!("{f} changed\n")).unwrap();
    }
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).section_len(StatusSection::Unstaged)
        }) == 2
    });
    settle(cx, window);

    // Twice on A while its diff is read: nothing opens.
    let held = gate::hold_next_working_diff(repo.root());
    assert_eq!(click_unstaged(cx, window, &ws, "status-a.txt"), "log");
    assert_eq!(click_unstaged(cx, window, &ws, "status-a.txt"), "log");
    gate::release(&held);
    late(cx, window);
    assert!(
        !ws.read_with(cx, |ws, _| ws.diff_is_open()),
        "the second click cancelled the first"
    );

    // A (held), then B: B's diff, and A's late answer does not replace it.
    let held = gate::hold_next_working_diff(repo.root());
    click_unstaged(cx, window, &ws, "status-a.txt");
    click_unstaged(cx, window, &ws, "status-b.txt");
    wait_until(cx, "B's diff", |cx| {
        diff_path(cx, &ws).as_deref() == Some("status-b.txt")
    });
    gate::release(&held);
    late(cx, window);
    assert_eq!(diff_path(cx, &ws).as_deref(), Some("status-b.txt"));
}

// -- the timing ------------------------------------------------------------------------------------------

/// A history of `n` commits built in one `fast-import`: commit `i` edits `s{i % 5}.txt`, the first one
/// also adds `rare.txt`, and the last one edits all six files (so its file list has them all).
fn big_repo(n: usize) -> tempfile::TempDir {
    use std::io::Write as _;
    let dir = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        assert!(std::process::Command::new("git")
            .args(args)
            .current_dir(dir.path())
            .status()
            .unwrap()
            .success());
    };
    git(&["init", "-q", "-b", "main"]);
    let mut stream = String::new();
    let blob = |stream: &mut String, path: &str, body: &str| {
        stream.push_str(&format!(
            "M 100644 inline {path}\ndata {}\n{body}\n",
            body.len()
        ));
    };
    for i in 1..=n {
        let msg = format!("commit-{i:05}");
        stream.push_str(&format!(
            "commit refs/heads/main\nmark :{i}\ncommitter T <t@example.com> {} +0000\ndata {}\n{msg}\n",
            1_600_000_000 + i * 60,
            msg.len()
        ));
        if i > 1 {
            stream.push_str(&format!("from :{}\n", i - 1));
        }
        if i == 1 {
            blob(&mut stream, "rare.txt", "rare 1\n");
        }
        if i == n {
            blob(&mut stream, "rare.txt", "rare 2\n");
            for f in 0..5 {
                blob(&mut stream, &format!("s{f}.txt"), &format!("last {i}\n"));
            }
        } else {
            blob(
                &mut stream,
                &format!("s{}.txt", i % 5),
                &format!("line {i}\n"),
            );
        }
        stream.push('\n');
    }
    let mut child = std::process::Command::new("git")
        .args(["fast-import", "--quiet"])
        .current_dir(dir.path())
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stream.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
    git(&["reset", "-q", "--hard", "main"]);
    dir
}

/// Milliseconds from the click on `path` to the first frame that draws its History with rows, and which
/// frame after the click that was (1: the very next one).
fn time_to_rows(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    path: &str,
) -> (f64, usize) {
    cx.executor().advance_clock(Duration::from_secs(2));
    let ix = ws
        .read_with(cx, |ws, cx| {
            ws.right
                .read(cx)
                .commit_file_paths()
                .iter()
                .position(|p| p == path)
        })
        .unwrap();
    let row = centre(cx, window, &format!("cfiles-row-{ix}"));
    // The pointer is moved there first (a hover repaint is not part of the click).
    VisualTestContext::from_window(window, cx).simulate_mouse_move(row, None, NONE);
    // The press and release go straight to the window, without waiting for the reads they start.
    let t0 = Instant::now();
    cx.update_window(window, |_, w, cx| {
        for input in [
            PlatformInput::MouseDown(MouseDownEvent {
                position: row,
                modifiers: NONE,
                button: MouseButton::Left,
                click_count: 1,
                first_mouse: false,
            }),
            PlatformInput::MouseUp(MouseUpEvent {
                position: row,
                modifiers: NONE,
                button: MouseButton::Left,
                click_count: 1,
            }),
        ] {
            w.dispatch_event(input, cx);
        }
    })
    .unwrap();
    let mut frames = 0;
    loop {
        one_frame(cx, window);
        frames += 1;
        let rows = history(cx, ws).is_some_and(|(p, rows)| p == path && !rows.is_empty());
        if rows {
            return (t0.elapsed().as_secs_f64() * 1000.0, frames);
        }
        assert!(t0.elapsed() < Duration::from_secs(30), "{path}: no rows");
        // Lets the window's tasks run (the answers landing), without waiting on the reads themselves.
        while cx.executor().tick() {}
        std::thread::sleep(Duration::from_micros(200));
    }
}

/// Time to the first frame with rows, opening a file's History the first time and again, on a history of
/// 3000 commits (`docs/developer/perf-budgets.md`). Run with
/// `cargo test -p gitpoulpi-desktop --test diff history_reopen_timing -- --ignored --nocapture`.
#[gpui_kit::test]
#[ignore]
fn history_reopen_timing(cx: &mut TestAppContext) {
    isolate_process_env();
    let dir = big_repo(3000);
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, dir.path(), prefs.path());
    std::mem::forget(prefs);
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) > 100
    });
    let out = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let head =
        gitpoulpi_core::domain::Oid::from_hex(String::from_utf8_lossy(&out.stdout).trim()).unwrap();
    select(cx, &ws, head);
    wait_until(cx, "the commit's files", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).commit_file_paths().len() == 6
        })
    });
    settle(cx, window);
    for path in ["rare.txt", "s0.txt"] {
        let (first, first_frame) = time_to_rows(cx, window, &ws, path);
        assert_eq!(click_file(cx, window, &ws, path), "log");
        let mut again = Vec::new();
        for _ in 0..5 {
            again.push(time_to_rows(cx, window, &ws, path));
            assert_eq!(click_file(cx, window, &ws, path), "log");
            settle(cx, window);
        }
        let mut ms: Vec<f64> = again.iter().map(|a| a.0).collect();
        ms.sort_by(f64::total_cmp);
        println!(
            "{path}: first open {first:.1} ms (frame {first_frame}); reopen median {:.1} ms, min {:.1}, max {:.1} (frames {:?})",
            ms[ms.len() / 2],
            ms[0],
            ms[ms.len() - 1],
            again.iter().map(|a| a.1).collect::<Vec<_>>()
        );
    }
}
