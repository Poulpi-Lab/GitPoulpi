//! What a step through the File History costs the operating system (`docs/developer/perf-budgets.md`,
//! "Desktop File History step"): no `git` process, no repository opened again (the commit reads share one
//! kept repository), no temporary file, and a file the File view read before is not read again. Counted,
//! not timed: on a machine whose files are scanned on access, each of those is what makes a step slow. The
//! counters are process-wide, so this test has a binary of its own.

mod commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_desktop::panels::file_views::history::HistoryPanel;
use gitpoulpi_link::history_model::ViewMode;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const COMMITS: usize = 10;

/// Every file under `dir`, recursively.
fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p.clone());
            }
            out.push(p);
        }
    }
    out.sort();
    out
}

/// The counters a step may move.
#[derive(Debug, Clone, PartialEq)]
struct Os {
    spawns: u64,
    object_read_opens: u64,
    file_view_reads: u64,
}

fn os() -> Os {
    Os {
        spawns: gitpoulpi_cli_backend::total_spawn_count(),
        object_read_opens: gitpoulpi_git2_backend::kept_open_count(),
        file_view_reads: gitpoulpi_link::file_view_reads(),
    }
}

/// Lets the debounce run out and the reads land, drawing as the window would, until `done` (10 s at most).
fn settle_until(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    what: &str,
    done: impl Fn(&mut TestAppContext) -> bool,
) {
    let t0 = Instant::now();
    loop {
        cx.executor().advance_clock(Duration::from_millis(10));
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        if done(cx) {
            return;
        }
        assert!(
            t0.elapsed() < Duration::from_secs(10),
            "{what}: not done after 10 s"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[gpui_kit::test]
fn a_file_history_step_starts_no_process_opens_nothing_again_and_writes_no_file(
    cx: &mut TestAppContext,
) {
    isolate_process_env();
    // A temporary folder of the test's own, so a file a step writes there is seen.
    let tmp = gitpoulpi_testkit::process_tempdir().unwrap();
    let tmp_path = tmp.path().join("temp");
    std::fs::create_dir_all(&tmp_path).unwrap();
    for var in ["TMPDIR", "TMP", "TEMP"] {
        std::env::set_var(var, &tmp_path);
    }
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    for r in 0..COMMITS {
        let body: String = (0..200)
            .map(|i| format!("line {i} of round {}\n", if i % 7 == r % 7 { r } else { 0 }))
            .collect();
        git_commit(&repo, "file.rs", &body, &format!("round {r}"));
    }
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= COMMITS
    });
    run(cx, window, "palette.focus_log");
    select(cx, &ws, oid_of_head(&repo));
    select_commit_file(cx, &ws, "file.rs");
    run(cx, window, "palette.history");
    wait_until(cx, "the history", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.history_view()
                .is_some_and(|h| h.read(cx).model().entries.len() == COMMITS)
        })
    });
    let history: Entity<HistoryPanel> = ws
        .read_with(cx, |ws, _| ws.history_view().cloned())
        .unwrap();
    let diff = ws.read_with(cx, |ws, _| ws.diff.clone());
    settle_until(cx, window, "the first diff", |cx| {
        diff.read_with(cx, |d, _| !d.is_loading() && d.row_count() > 0)
    });
    // One step first: the commit reads' repository is opened once, here.
    let before = diff.read_with(cx, |d, _| d.builds());
    history.update(cx, |h, cx| h.move_by(1, false, cx));
    settle_until(cx, window, "the warm-up step", |cx| {
        diff.read_with(cx, |d, _| d.builds() > before && !d.is_loading())
    });

    let files = |repo_root: &Path| {
        let mut all = files_under(&repo_root.join(".git"));
        all.extend(files_under(&tmp_path));
        all
    };
    let files_before = files(repo.root());

    // The Diff mode: four steps down.
    let at = os();
    for _ in 0..4 {
        let before = diff.read_with(cx, |d, _| d.builds());
        history.update(cx, |h, cx| h.move_by(1, false, cx));
        settle_until(cx, window, "a diff step", |cx| {
            diff.read_with(cx, |d, _| d.builds() > before && !d.is_loading())
        });
    }
    let after = os();
    assert_eq!(after.spawns, at.spawns, "Diff steps started git processes");
    assert_eq!(
        after.object_read_opens, at.object_read_opens,
        "Diff steps opened the repository again"
    );

    // The File mode: three steps up read each file once, then three steps back down read nothing.
    history.update(cx, |h, cx| h.set_mode(ViewMode::File, cx));
    settle_until(cx, window, "the File mode", |cx| {
        history.read_with(cx, |h, cx| {
            h.insight().is_some_and(|p| p.read(cx).rows() > 0)
        })
    });
    let panel = history.read_with(cx, |h, _| h.insight().cloned()).unwrap();
    let at = os();
    let step = |by: isize, cx: &mut TestAppContext| {
        let before = panel.read_with(cx, |p, _| p.reads());
        history.update(cx, |h, cx| h.move_by(by, false, cx));
        settle_until(cx, window, "a File step", |cx| {
            panel.read_with(cx, |p, _| p.reads() > before && p.rows() > 0)
        });
    };
    for _ in 0..3 {
        step(-1, cx);
    }
    let up = os();
    assert_eq!(up.spawns, at.spawns, "File steps started git processes");
    assert_eq!(
        up.object_read_opens, at.object_read_opens,
        "File steps opened the repository again"
    );
    assert_eq!(
        up.file_view_reads - at.file_view_reads,
        3,
        "three File steps to new commits read three files"
    );
    for _ in 0..3 {
        step(1, cx);
    }
    let back = os();
    assert_eq!(
        back.file_view_reads, up.file_view_reads,
        "File steps back to commits read before read their files again"
    );
    assert_eq!(
        back.spawns, at.spawns,
        "File steps back started git processes"
    );

    let files_after = files(repo.root());
    let new: Vec<_> = files_after
        .iter()
        .filter(|p| !files_before.contains(p))
        .collect();
    assert!(new.is_empty(), "the steps wrote files: {new:?}");
    drop(tmp);
}
