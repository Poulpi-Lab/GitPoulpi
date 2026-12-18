//! The desktop's loading and action timings on a big repository (`docs/developer/perf-budgets.md`,
//! "Desktop loading and action latency"): the window's first frame and first Log rows, a frame of the Log,
//! held keys and page steps through a big graph, a commit's files and diff, the palette, tabs (a new one,
//! a warm one, one outside the warm set that reads its Log again), and the feedback of a stage, a commit
//! and a checkout; and the "frames:" rows ("Desktop frames"): the frames a Log wheel, the pointer over
//! the rows, a resize, a big diff's wheel and warm tab switches draw, their CPU and which panes rendered.
//! Report only (ignored), run in release:
//!
//! `cargo test -p gitpoulpi-desktop --release --test perf_bench_window -- --ignored --nocapture`
//!
//! The repository is `gitpoulpi_testkit::BigHistory` (50,000 commits, about 600 branches and tags) built
//! once under the root workspace's `target/perf/` (`GITPOULPI_BENCH_COMMITS` for another size,
//! `GITPOULPI_BENCH_REPO` for an existing repository, never mutated: the actions run on clones). The
//! window runs on the test platform: the layout and the paint walk are the real ones, the GPU submission
//! is not, so a frame here is the CPU side of a frame.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gitpoulpi_desktop::app::tabs::model::Which;
use gitpoulpi_desktop::app::tabs::shell_of;
use gitpoulpi_desktop::app::{self, Overrides, Shell, Workspace};
use gitpoulpi_desktop::commands;
use gitpoulpi_desktop::daemon::Backend;
use gitpoulpi_desktop::ref_target::RefTarget;
use gitpoulpi_testkit::{isolate_process_env, BigHistory};
use gpui_kit::{
    point, px, size, AnyWindowHandle, AppContext as _, Entity, Keystroke, Modifiers, Pixels, Point,
    ScrollDelta, ScrollEvent, ScrollSource, TestAppContext, TouchPhase, VisualTestContext,
};

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// Median, p90 and max of `v` (ms).
fn spread(v: &mut [f64]) -> String {
    if v.is_empty() {
        return "-".into();
    }
    v.sort_by(f64::total_cmp);
    let q = |p: f64| v[((v.len() as f64 - 1.0) * p).round() as usize];
    format!("median {:.1}, p90 {:.1}, max {:.1}", q(0.5), q(0.9), q(1.0))
}

/// The CPU time this thread (the window's) has used, in ms: what a key or a frame costs the window
/// whatever else the machine runs (the daemon's work runs on other threads). 0 where not measured.
fn thread_cpu_ms() -> f64 {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        let mut t = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: a valid out pointer for the calling thread's clock.
        unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
        t.tv_sec as f64 * 1000.0 + t.tv_nsec as f64 / 1e6
    }
    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    {
        0.0
    }
}

thread_local! {
    /// The window thread's CPU time of each [`key`] since the last [`take_cpu`].
    static CPU: std::cell::RefCell<Vec<f64>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn take_cpu() -> Vec<f64> {
    CPU.with(|c| std::mem::take(&mut *c.borrow_mut()))
}

/// Wall time of keys or frames, then the window thread's CPU time of the same keys.
fn keys_line(wall: &mut [f64]) -> String {
    format!("{} | UI CPU {}", spread(wall), spread(&mut take_cpu()))
}

fn bench_repo() -> PathBuf {
    if let Some(p) = std::env::var_os("GITPOULPI_BENCH_REPO") {
        return PathBuf::from(p);
    }
    let commits = std::env::var("GITPOULPI_BENCH_COMMITS")
        .ok()
        .and_then(|c| c.parse().ok())
        .unwrap_or(50_000);
    let shape = BigHistory {
        commits,
        ..BigHistory::default()
    };
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/perf")
        .join(format!("big-history-{commits}"));
    let t = Instant::now();
    shape.build_in(&dir).unwrap();
    eprintln!(
        "bench repository {} ready in {:.0} ms",
        dir.display(),
        ms(t.elapsed())
    );
    dir
}

/// A clone of `repo` the bench may change (objects shared with it: quick, on any disk).
fn clone_of(repo: &Path, into: &Path, name: &str) -> PathBuf {
    let dest = into.join(name);
    let out = std::process::Command::new("git")
        .args(["clone", "-q", "--shared"])
        .arg(repo)
        .arg(&dest)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for args in [
        ["config", "user.name", "Dev"],
        ["config", "user.email", "dev@example.com"],
    ] {
        std::process::Command::new("git")
            .args(args)
            .current_dir(&dest)
            .output()
            .unwrap();
    }
    dest
}

/// One frame, as the window draws after an input; its time.
fn frame(cx: &mut TestAppContext, window: AnyWindowHandle) -> f64 {
    let t = Instant::now();
    cx.update_window(window, |_, w, cx| {
        w.refresh();
        w.draw(cx).clear(cx);
    })
    .unwrap();
    ms(t.elapsed())
}

thread_local! {
    static CLOCK: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

/// Moves the test clock on by the real time since it last moved, so the window's timers (debounces,
/// polls) fire after the real delays they ask for.
fn sync_clock(cx: &mut TestAppContext) {
    let now = Instant::now();
    let last = CLOCK.with(|c| c.replace(Some(now))).unwrap_or(now);
    cx.executor().advance_clock(now - last);
}

/// Runs the window (timers included, drawing every turn) until `done`; the time it took.
fn until(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    what: &str,
    mut done: impl FnMut(&mut TestAppContext) -> bool,
) -> f64 {
    let t = Instant::now();
    loop {
        cx.run_until_parked();
        if done(cx) {
            frame(cx, window);
            return ms(t.elapsed());
        }
        frame(cx, window);
        if done(cx) {
            return ms(t.elapsed());
        }
        assert!(
            t.elapsed() < Duration::from_secs(60),
            "{what}: not done after 60 s"
        );
        std::thread::sleep(Duration::from_micros(300));
        sync_clock(cx);
    }
}

/// A key press and the frame that shows it; the time of both.
fn key(cx: &mut TestAppContext, window: AnyWindowHandle, k: &'static str) -> f64 {
    sync_clock(cx);
    let cpu = thread_cpu_ms();
    let t = Instant::now();
    cx.update_window(window, |_, w, cx| {
        w.dispatch_keystroke(Keystroke::parse(k).unwrap(), cx);
    })
    .unwrap();
    let a = t.elapsed();
    cx.run_until_parked();
    let b = t.elapsed();
    frame(cx, window);
    let used = thread_cpu_ms() - cpu;
    CPU.with(|c| c.borrow_mut().push(used));
    if std::env::var_os("BENCH_SPLIT").is_some() {
        eprintln!(
            "key {k}: dispatch {:.1} parked {:.1} frame {:.1}",
            ms(a),
            ms(b - a),
            ms(t.elapsed() - b)
        );
    }
    ms(t.elapsed())
}

/// What the frames `n` inputs drew cost: the frames (every frame renders the shell), the window
/// thread's CPU time per frame (the inputs' dispatch included), and how many times the Log, the Refs and
/// the right pane rendered (`util::render_count`): a pane the input did not change is drawn from its
/// last frame.
fn frames_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    n: usize,
    mut input: impl FnMut(&mut VisualTestContext, usize),
) -> String {
    use gitpoulpi_desktop::util::render_count::{renders, Pane};
    let panes = || [Pane::Log, Pane::Refs, Pane::Right].map(renders);
    let shell = cx.update(|cx| shell_of(cx).expect("the shell"));
    let frames = |cx: &mut TestAppContext| shell.read_with(cx, |s, _| s.renders());
    cx.run_until_parked();
    let (f0, before) = (frames(cx), panes());
    let cpu = thread_cpu_ms();
    let mut v = VisualTestContext::from_window(window, cx);
    for i in 0..n {
        sync_clock(cx);
        input(&mut v, i);
        v.run_until_parked();
    }
    let cpu = thread_cpu_ms() - cpu;
    let (f, after) = (frames(cx) - f0, panes());
    format!(
        "{f} frames | UI CPU {:.2} ms a frame | renders: Log {}, Refs {}, right {}",
        cpu / f.max(1) as f64,
        after[0] - before[0],
        after[1] - before[1],
        after[2] - before[2],
    )
}

/// [`frames_of`] with the side panes' cache off, then on, then off again (`util::pane_cache`): the same
/// input three times, so the first pass warms what the input reads (a commit's files, the rows' layout)
/// and the two passes compared run on the same warm state.
fn frames_ab(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    n: usize,
    mut input: impl FnMut(&mut VisualTestContext, usize),
) -> String {
    use gitpoulpi_desktop::util::pane_cache::set_enabled;
    set_enabled(false);
    let _warm = frames_of(cx, window, n, &mut input);
    set_enabled(true);
    let on = frames_of(cx, window, n, &mut input);
    set_enabled(false);
    let off = frames_of(cx, window, n, &mut input);
    set_enabled(true);
    format!("pane cache on: {on}\n      pane cache off: {off}")
}

/// A wheel notch (`notches` > 0 scrolls down) at `at`, with no pointer move.
fn wheel(v: &mut VisualTestContext, at: Point<Pixels>, notches: f32) {
    v.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Lines(point(0.0, -3.0 * notches)),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
    });
}

fn run(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) {
    cx.update_window(window, |_, w, cx| commands::run_id(id, w, cx))
        .unwrap();
}

fn rows(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count())
}

fn active_ws(cx: &mut TestAppContext, shell: &Entity<Shell>) -> Option<Entity<Workspace>> {
    shell.read_with(cx, |s, _| s.active_workspace())
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[gpui_kit::test]
#[ignore]
fn desktop_perf_bench(cx: &mut TestAppContext) {
    isolate_process_env();
    let big = bench_repo();
    let scratch = gitpoulpi_testkit::process_tempdir().unwrap();
    let work = clone_of(&big, scratch.path(), "work");
    // A big diff on top: a 20,000-line file, a third of its lines changed (13,334 rows).
    let line =
        |i: usize, op: &str| format!("fn f{i}(x: u32) -> u32 {{ x.{op}({i}) + {} }}\n", i * 7);
    let text = |changed: bool| -> String {
        (0..20_000)
            .map(|i| {
                line(
                    i,
                    if changed && i % 3 == 0 {
                        "wrapping_add"
                    } else {
                        "wrapping_mul"
                    },
                )
            })
            .collect()
    };
    std::fs::write(work.join("big.rs"), text(false)).unwrap();
    git(&work, &["add", "big.rs"]);
    git(&work, &["commit", "-qm", "Add big.rs"]);
    std::fs::write(work.join("big.rs"), text(true)).unwrap();
    git(&work, &["commit", "-qam", "Change a third of big.rs"]);
    let prefs = scratch.path().join("prefs");
    std::fs::create_dir_all(&prefs).unwrap();
    let mut report: Vec<(String, String)> = Vec::new();

    // -- the window ---------------------------------------------------------------------------------
    cx.executor().allow_parking();
    let t0 = Instant::now();
    cx.update(|cx| {
        app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(&prefs)),
            &Overrides::default(),
        )
        .unwrap()
    });
    let init = ms(t0.elapsed());
    let t = Instant::now();
    let backend = Backend::start(&work).unwrap();
    let (window, ws) = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    let opened = ms(t.elapsed());
    let first = frame(cx, window);
    let shown = ms(t0.elapsed());
    let to_rows = until(cx, window, "the Log's rows", |cx| rows(cx, &ws) > 50);
    let total = ms(t0.elapsed());
    report.push((
        "start: init / open window / first frame".into(),
        format!("{init:.1} / {opened:.1} / {first:.1} ms (first frame at {shown:.1} ms)"),
    ));
    report.push((
        "start: first Log rows".into(),
        format!("{total:.1} ms from start ({to_rows:.1} after the first frame)"),
    ));
    let shell = cx.update(|cx| shell_of(cx).expect("the shell"));
    // Let the first page's follow-ups (the commit total, pictures, the status) land.
    for _ in 0..40 {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        frame(cx, window);
    }
    run(cx, window, "palette.focus_log");
    cx.run_until_parked();

    // -- a frame of the Log -------------------------------------------------------------------------
    let mut idle_cpu = Vec::new();
    let mut idle: Vec<f64> = (0..30)
        .map(|_| {
            let c = thread_cpu_ms();
            let wall = frame(cx, window);
            idle_cpu.push(thread_cpu_ms() - c);
            wall
        })
        .collect();
    report.push((
        "Log frame, nothing changed".into(),
        format!("{} | UI CPU {}", spread(&mut idle), spread(&mut idle_cpu)),
    ));

    // `BENCH_PROFILE=down|idle|palette`: only that, over and over, for a profiler.
    match std::env::var("BENCH_PROFILE").as_deref() {
        Ok("down") => {
            for i in 0..6000 {
                key(cx, window, if i % 400 < 200 { "down" } else { "up" });
            }
            return;
        }
        Ok("idle") => {
            for _ in 0..10000 {
                frame(cx, window);
            }
            return;
        }
        Ok("palette") => {
            for _ in 0..400 {
                key(cx, window, "ctrl-p");
                for c in ["c", "h", "e", "c", "k"] {
                    key(cx, window, c);
                }
                for _ in 0..5 {
                    key(cx, window, "backspace");
                }
                key(cx, window, "escape");
            }
            return;
        }
        _ => {}
    }

    // -- frames: what the frames of an input cost (`frames_of`) -----------------------------------------
    let list = ws
        .read_with(cx, |ws, cx| ws.log.read(cx).list_bounds())
        .expect("the Log's rows drawn");
    let mid = list.center();
    let line = frames_ab(cx, window, 120, |v, i| {
        wheel(v, mid, if i < 60 { 1.0 } else { -1.0 })
    });
    report.push(("frames: Log wheel x120 (down, up)".into(), line));
    let top = list.origin.y + px(4.0);
    let x = list.origin.x + list.size.width * 0.45;
    let line = frames_ab(cx, window, 400, |v, i| {
        let step = if i < 200 { i } else { 399 - i } as f32;
        v.simulate_mouse_move(point(x, top + px(3.0 * step)), None, Modifiers::default());
    });
    report.push(("frames: pointer over 27 Log rows, 3 px steps".into(), line));
    let was = cx.update_window(window, |_, w, _| w.bounds().size).unwrap();
    let line = frames_ab(cx, window, 40, |v, i| {
        let dw = if i % 2 == 0 {
            -8.0 * (i as f32 + 1.0)
        } else {
            0.0
        };
        v.simulate_resize(size(was.width + px(dw), was.height));
    });
    report.push(("frames: window resize x40".into(), line));
    VisualTestContext::from_window(window, cx).simulate_resize(was);
    cx.run_until_parked();
    // The pointer moving within one row: the frames of entering it, then none.
    let line = frames_ab(cx, window, 20, |v, i| {
        v.simulate_mouse_move(
            point(x + px(i as f32), top + px(1.0)),
            None,
            Modifiers::default(),
        );
    });
    report.push(("frames: pointer moves inside one row x20".into(), line));
    // The Log's keys: the selection moves, the right pane shows the commit (it renders: its input changed).
    let line = frames_ab(cx, window, 40, |v, i| {
        let k = if i < 20 { "down" } else { "up" };
        v.update(|w, cx| {
            w.dispatch_keystroke(Keystroke::parse(k).unwrap(), cx);
        });
    });
    report.push(("frames: Log keys down/up x40".into(), line));

    // -- moving through the graph -------------------------------------------------------------------
    take_cpu();
    let mut down: Vec<f64> = (0..200).map(|_| key(cx, window, "down")).collect();
    report.push(("held Down x200, key + frame".into(), keys_line(&mut down)));
    let mut pages: Vec<f64> = (0..60).map(|_| key(cx, window, "pagedown")).collect();
    report.push(("PageDown x60, key + frame".into(), keys_line(&mut pages)));
    let loaded = ws.read_with(cx, |ws, cx| ws.log.read(cx).loaded_commits());
    report.push((
        "commits loaded after the page steps".into(),
        loaded.to_string(),
    ));
    // One press, then the window runs until the page is in. Not a press per turn of the wait: each
    // press is a key, a run until parked and a frame (40-90 ms on a loaded machine) and asks the
    // selected commit's diff again, so the row counted whole turns of that loop on top of the page
    // (180 ms for a page the daemon answered in about 20).
    let t = Instant::now();
    let press = key(cx, window, "end");
    until(cx, window, "a page at the end", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).loaded_commits()) > loaded
    });
    let end = ms(t.elapsed());
    report.push((
        "End: the next page shown".into(),
        format!("{end:.1} ms (the key and its frame {press:.1} ms)"),
    ));
    take_cpu();
    let mut far: Vec<f64> = (0..30).map(|_| key(cx, window, "pageup")).collect();
    report.push(("PageUp x30 deep in the graph".into(), keys_line(&mut far)));
    key(cx, window, "home");

    // -- a commit's files and a diff ----------------------------------------------------------------
    let mut files = Vec::new();
    let mut diffs = Vec::new();
    for step in 0..8 {
        let target = ws.read_with(cx, |ws, cx| {
            let log = ws.log.read(cx);
            let rows = log.commit_rows();
            rows[(step * 37 + 5) % rows.len().min(400)]
        });
        let t = Instant::now();
        ws.update(cx, |ws, cx| ws.log.update(cx, |l, cx| l.select(target, cx)));
        let oid = ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit());
        until(cx, window, "the commit's files", |cx| {
            ws.read_with(cx, |ws, cx| {
                let r = ws.right.read(cx);
                r.shows_commit() && !r.commit_file_paths().is_empty()
            })
        });
        files.push(ms(t.elapsed()));
        let path = ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).commit_file_paths()[0].clone()
        });
        let _ = oid;
        let t = Instant::now();
        ws.update(cx, |ws, cx| {
            ws.right.update(cx, |r, cx| {
                r.select_file(&path, gitpoulpi_desktop::ref_target::FileSide::Commit, cx)
            })
        });
        run(cx, window, "palette.open_diff");
        let diff = ws.read_with(cx, |ws, _| ws.diff.clone());
        until(cx, window, "the diff", |cx| {
            diff.read_with(cx, |d, _| !d.is_loading() && d.row_count() > 0)
        });
        diffs.push(ms(t.elapsed()));
        key(cx, window, "escape");
        run(cx, window, "palette.focus_log");
        cx.run_until_parked();
    }
    report.push((
        "select a commit: its files shown".into(),
        spread(&mut files),
    ));
    report.push(("open a commit file's diff".into(), spread(&mut diffs)));

    // The big diff on top, scrolled with the wheel.
    let target = ws.read_with(cx, |ws, cx| ws.log.read(cx).commit_rows()[0]);
    ws.update(cx, |ws, cx| ws.log.update(cx, |l, cx| l.select(target, cx)));
    until(cx, window, "the big commit's files", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).commit_file_paths() == vec!["big.rs".to_string()]
        })
    });
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.select_file(
                "big.rs",
                gitpoulpi_desktop::ref_target::FileSide::Commit,
                cx,
            )
        })
    });
    run(cx, window, "palette.open_diff");
    let diff = ws.read_with(cx, |ws, _| ws.diff.clone());
    until(cx, window, "the big diff", |cx| {
        diff.read_with(cx, |d, _| !d.is_loading() && d.row_count() > 10_000)
    });
    let body = diff.read_with(cx, |d, _| d.body_bounds()).center();
    let line = frames_of(cx, window, 120, |v, i| {
        wheel(v, body, if i < 60 { 1.0 } else { -1.0 })
    });
    report.push(("frames: big diff wheel x120 (down, up)".into(), line));
    key(cx, window, "escape");
    run(cx, window, "palette.focus_log");
    cx.run_until_parked();

    // -- the palette --------------------------------------------------------------------------------
    let mut open = Vec::new();
    let mut open_cpu = Vec::new();
    let mut typed = Vec::new();
    let mut typed_cpu = Vec::new();
    for _ in 0..5 {
        take_cpu();
        open.push(key(cx, window, "ctrl-p"));
        open_cpu.extend(take_cpu());
        for c in ["c", "h", "e", "c", "k"] {
            typed.push(key(cx, window, c));
        }
        for _ in 0..5 {
            typed.push(key(cx, window, "backspace"));
        }
        typed_cpu.extend(take_cpu());
        key(cx, window, "escape");
    }
    report.push((
        "palette: open (key + frame)".into(),
        format!("{} | UI CPU {}", spread(&mut open), spread(&mut open_cpu)),
    ));
    report.push((
        "palette: type / erase a letter".into(),
        format!("{} | UI CPU {}", spread(&mut typed), spread(&mut typed_cpu)),
    ));

    // -- a dialog -----------------------------------------------------------------------------------
    let mut dialog = Vec::new();
    for _ in 0..5 {
        let t = Instant::now();
        run(cx, window, "git_prefix.new_branch");
        cx.run_until_parked();
        frame(cx, window);
        dialog.push(ms(t.elapsed()));
        key(cx, window, "escape");
        cx.run_until_parked();
    }
    report.push((
        "New branch dialog: open + frame".into(),
        spread(&mut dialog),
    ));

    // -- actions --------------------------------------------------------------------------------------
    std::fs::write(work.join("src/mod00/file0000.txt"), "changed\n").unwrap();
    let wip = until(cx, window, "the change seen", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).has_wip_row())
    });
    report.push(("outside edit: WIP row shown".into(), format!("{wip:.1} ms")));
    let t = Instant::now();
    ws.update(cx, |ws, cx| ws.right.update(cx, |r, cx| r.stage_all(cx)));
    until(cx, window, "staged", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right
                .read(cx)
                .row_paths(gitpoulpi_app::palette::vocab::status_pane::StatusSection::Staged)
                .len()
                == 1
        })
    });
    report.push((
        "stage all: Staged list shows it".into(),
        format!("{:.1} ms", ms(t.elapsed())),
    ));
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| {
            ws.right
                .update(cx, |r, cx| r.set_message("bench commit", "", w, cx))
        })
    })
    .unwrap();
    let before = git(&work, &["rev-parse", "HEAD"]);
    let t = Instant::now();
    run(cx, window, "composer.commit");
    until(cx, window, "the commit in the Log", |cx| {
        let top = ws.read_with(cx, |ws, cx| {
            ws.log
                .read(cx)
                .graph()
                .nodes
                .first()
                .map(|n| n.id.to_string())
        });
        top.is_some_and(|t| t != before)
    });
    report.push((
        "commit: new commit at the top of the Log".into(),
        format!("{:.1} ms", ms(t.elapsed())),
    ));
    git(&work, &["branch", "bench-side", "HEAD~5"]);
    until(cx, window, "the branch listed", |cx| {
        ws.update(cx, |ws, cx| {
            ws.refs.update(cx, |r, cx| {
                r.select_target(&RefTarget::Local("bench-side".into()), cx)
            })
        })
    });
    let t = Instant::now();
    run(cx, window, "palette.checkout_selected_ref");
    until(cx, window, "the checkout shown", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .snapshot()
                .head()
                .is_some_and(|(name, _)| name == "bench-side")
        })
    });
    report.push((
        "checkout: the Refs show the new HEAD".into(),
        format!("{:.1} ms", ms(t.elapsed())),
    ));

    // -- tabs -----------------------------------------------------------------------------------------
    let mut new_tab = Vec::new();
    for n in 1..=3 {
        let path = clone_of(&big, scratch.path(), &format!("tab{n}"));
        let t = Instant::now();
        cx.update_window(window, |_, w, cx| {
            shell.update(cx, |s, cx| s.open_path(&path, w, cx))
        })
        .unwrap();
        until(cx, window, "the new tab's Log", |cx| {
            active_ws(cx, &shell).is_some_and(|ws| {
                ws.read_with(cx, |w, _| {
                    gitpoulpi_session::same_repo_path(&w.backend().repo_root(), &path)
                }) && rows(cx, &ws) > 50
            })
        });
        new_tab.push(ms(t.elapsed()));
    }
    report.push((
        "open a repository in a new tab".into(),
        spread(&mut new_tab),
    ));
    // Tabs 0..3 are open, 1, 2, 3 are warm (the last three shown); 0 gave its Log back.
    let mut warm = Vec::new();
    for i in [2usize, 3, 2, 3, 1, 3] {
        let t = Instant::now();
        cx.update_window(window, |_, w, cx| {
            shell.update(cx, |s, cx| s.activate(Which::Repo(i), w, cx))
        })
        .unwrap();
        until(cx, window, "the warm tab", |cx| {
            shell.read_with(cx, |s, _| s.active_tab()) == Which::Repo(i)
        });
        warm.push(ms(t.elapsed()));
    }
    report.push(("switch to a warm tab".into(), spread(&mut warm)));
    let line = frames_ab(cx, window, 12, |v, i| {
        let to = [2usize, 3][i % 2];
        v.update(|w, cx| shell.update(cx, |s, cx| s.activate(Which::Repo(to), w, cx)));
    });
    report.push(("frames: warm tab switch x12".into(), line));
    let mut cold = Vec::new();
    for i in [0usize, 1, 2, 0, 3, 1] {
        let was_cold = shell
            .read_with(cx, |s, _| s.workspace_at(i))
            .is_some_and(|ws| ws.read_with(cx, |w, cx| w.is_cold(cx)));
        let t = Instant::now();
        cx.update_window(window, |_, w, cx| {
            shell.update(cx, |s, cx| s.activate(Which::Repo(i), w, cx))
        })
        .unwrap();
        until(cx, window, "the cold tab", |cx| {
            shell.read_with(cx, |s, _| s.active_tab()) == Which::Repo(i)
                && active_ws(cx, &shell).is_some_and(|ws| rows(cx, &ws) > 50)
        });
        if was_cold {
            cold.push(ms(t.elapsed()));
        }
    }
    report.push((
        format!(
            "switch to a tab outside the warm set ({} switches)",
            cold.len()
        ),
        spread(&mut cold),
    ));

    println!("\n== desktop perf bench ({})", big.display());
    for (what, value) in &report {
        println!("{what:<58} {value}");
    }
    std::mem::forget(scratch);
}
