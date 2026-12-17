//! Headless tests of the Blame view and the File View on the real main window: the runs per revision with
//! their age heat and author colours, the keys (hunk moves, go to line, the card, the annotation width),
//! the commit's diff of the file (the pending wish), Blame at the parent, the history, the working changes'
//! "not committed yet" lines, the menu and closing. Fixture repositories and a temporary config directory.

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_core::domain::Oid;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::file_views::insight::{InsightPanel, Mode};
use gitpoulpi_desktop::ref_target::FileSide;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

/// `wait_until` that also moves the executor's clock (selection debounces are timers).
fn wait_until(
    cx: &mut TestAppContext,
    what: &str,
    mut done: impl FnMut(&mut TestAppContext) -> bool,
) {
    commit_ops_common::wait_until(cx, what, |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(60));
        done(cx)
    });
}

fn commit_as(repo: &FixtureRepo, who: &str, date: &str, file: &str, text: &str, message: &str) {
    std::fs::write(repo.root().join(file), text).unwrap();
    repo.git(&["add", "--", file]);
    let name = format!("user.name={who}");
    let email = format!("user.email={}@example.com", who.to_lowercase());
    let date = format!("--date={date}T12:00:00");
    repo.git(&[
        "-c", &name, "-c", &email, "commit", "-q", &date, "-m", message,
    ]);
}

/// f.txt: Ada writes three lines (2020), Ben rewrites the second (2021), Ada adds a fourth (2022).
fn blame_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    commit_as(
        &repo,
        "Ada",
        "2020-01-01",
        "f.txt",
        "alpha\nbeta\ngamma\n",
        "Ada writes f",
    );
    commit_as(
        &repo,
        "Ben",
        "2021-01-01",
        "f.txt",
        "alpha\nBETA\ngamma\n",
        "Ben shouts beta",
    );
    commit_as(
        &repo,
        "Ada",
        "2022-01-01",
        "f.txt",
        "alpha\nBETA\ngamma\ndelta\n",
        "Ada adds delta",
    );
    repo
}

fn paint(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn open_blame(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
) -> (AnyWindowHandle, Entity<Workspace>, Entity<InsightPanel>) {
    let (window, ws) = open_log(cx, repo, 4);
    remember_all(cx, &ws);
    select(cx, &ws, oid_of_head(repo));
    crate::commit_ops_common::select_commit_file(cx, &ws, "f.txt");
    run(cx, window, "palette.blame");
    wait_until(cx, "the blame", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.insight_view()
                .is_some_and(|i| i.read(cx).blame_state().is_some())
        })
    });
    let panel = ws
        .read_with(cx, |ws, _| ws.insight_view().cloned())
        .unwrap();
    paint(cx, window);
    (window, ws, panel)
}

fn cursor(cx: &mut TestAppContext, panel: &Entity<InsightPanel>) -> usize {
    panel.read_with(cx, |p, _| p.cursor())
}

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|c| c.text()))
}

#[gpui_kit::test]
fn blame_groups_lines_per_revision_with_age_heat_and_an_author_colour(cx: &mut TestAppContext) {
    let repo = blame_repo();
    let (_window, _ws, panel) = open_blame(cx, &repo);
    panel.read_with(cx, |p, _| {
        let b = p.blame_state().unwrap();
        // alpha / BETA / gamma / delta: four runs, the first and third are Ada's first commit.
        assert_eq!(b.hunks.len(), 4);
        assert_eq!(b.hunks[0].commit, b.hunks[2].commit);
        assert_ne!(b.hunks[0].commit, b.hunks[1].commit);
        // Age heat: the oldest line is cold (0), the newest hot (1), Ben's in between.
        assert_eq!(b.hunks[0].heat, 0.0);
        assert_eq!(b.hunks[3].heat, 1.0);
        assert!(b.hunks[1].heat > 0.0 && b.hunks[1].heat < 1.0);
        // An author keeps one colour; another author has another.
        assert_eq!(b.hunks[0].color, b.hunks[3].color);
        assert_ne!(b.hunks[0].color, b.hunks[1].color);
        assert!(b.hunks.iter().all(|h| !h.uncommitted));
        assert_eq!(p.rows(), 4);
    });
}

#[gpui_kit::test]
fn the_blame_keys_move_between_hunks_go_to_a_line_and_show_the_card(cx: &mut TestAppContext) {
    let repo = blame_repo();
    let (window, ws, panel) = open_blame(cx, &repo);
    assert_eq!(cursor(cx, &panel), 0);
    press(cx, window, "n");
    assert_eq!(cursor(cx, &panel), 1);
    press(cx, window, "p");
    assert_eq!(cursor(cx, &panel), 0);
    // The next hunk of the same commit: line 0 and line 2 are one commit's.
    press(cx, window, "shift-n");
    assert_eq!(cursor(cx, &panel), 2);
    press(cx, window, "shift-p");
    assert_eq!(cursor(cx, &panel), 0);
    // No other hunk of line 1's commit: the status line says so and the cursor stays.
    press(cx, window, "n");
    press(cx, window, "shift-n");
    assert_eq!(cursor(cx, &panel), 1);
    assert!(notice(cx, &ws).contains("no other"), "{}", notice(cx, &ws));
    press(cx, window, "shift-g");
    assert_eq!(cursor(cx, &panel), 3);

    // Go to line: `g` opens the prompt, the digits and Enter go there.
    press(cx, window, "g");
    assert!(panel.read_with(cx, |p, _| p.goto_open()));
    cx.update_window(window, |_, w, cx| {
        panel.update(cx, |p, cx| p.goto_set("2", w, cx))
    })
    .unwrap();
    press(cx, window, "enter");
    assert!(!panel.read_with(cx, |p, _| p.goto_open()));
    assert_eq!(cursor(cx, &panel), 1);

    // The card: `i` shows it, Esc closes it first and the view stays; Esc again closes the view.
    press(cx, window, "i");
    assert!(panel.read_with(cx, |p, _| p.card_open()));
    press(cx, window, "escape");
    assert!(!panel.read_with(cx, |p, _| p.card_open()));
    assert!(ws.read_with(cx, |ws, _| ws.insight_view().is_some()));

    // The annotation column: `>` widens, `<` narrows.
    let cols = panel.read_with(cx, |p, _| p.annotation_cols());
    press(cx, window, ">");
    assert_eq!(panel.read_with(cx, |p, _| p.annotation_cols()), cols + 4);
    press(cx, window, "< <");
    assert_eq!(panel.read_with(cx, |p, _| p.annotation_cols()), cols - 4);

    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.insight_view().is_none() && !ws.view_open()));
}

#[gpui_kit::test]
fn the_commit_of_a_hunk_is_copied_shown_in_the_log_and_its_diff_of_the_file_opens(
    cx: &mut TestAppContext,
) {
    let repo = blame_repo();
    let ben = oid(&repo, "HEAD~1");
    let (window, ws, panel) = open_blame(cx, &repo);
    press(cx, window, "n");
    assert_eq!(cursor(cx, &panel), 1);
    // Shift+Y: the hunk's commit, not the file's.
    press(cx, window, "shift-y");
    assert_eq!(clipboard(cx), Some(ben.to_hex()));
    // The line says what went on the clipboard, the whole SHA, as the terminal UI's.
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::input::copied(
            gitpoulpi_i18n::msg::blame_view::WHAT_SHA.get(),
            ben.to_hex()
        )
    );

    // `d`: the commit's diff of this file, through the shared pending wish.
    press(cx, window, "d");
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.diff_is_open()
                && ws.diff.read(cx).current_path().as_deref() == Some(std::path::Path::new("f.txt"))
        })
    });
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit()),
        Some(ben)
    );
    assert!(ws.read_with(cx, |ws, _| ws.insight_view().is_none()));
}

#[gpui_kit::test]
fn blame_at_the_parent_the_history_and_show_in_the_log_follow_the_hunk(cx: &mut TestAppContext) {
    let repo = blame_repo();
    let ada = oid(&repo, "HEAD~2");
    let ben = oid(&repo, "HEAD~1");
    let (window, ws, panel) = open_blame(cx, &repo);
    // Line 0 was added by the first commit: nothing earlier to blame, said in the status line.
    press(cx, window, "b");
    assert!(
        notice(cx, &ws).contains("nothing earlier"),
        "{}",
        notice(cx, &ws)
    );
    // Line 1 is Ben's: its parent is Ada's commit, which the file had the old line from.
    press(cx, window, "n b");
    wait_until(cx, "the blame at the parent", |cx| {
        panel.read_with(cx, |p, _| p.target().at == ada)
    });
    wait_until(cx, "the old blame", |cx| {
        panel.read_with(cx, |p, _| {
            p.blame_state()
                .is_some_and(|b| b.lines.get(1).is_some_and(|l| l.content == "beta"))
        })
    });
    // File history from the blame (Shift+H) opens the History view on the same file, walking from the
    // revision on show (Ada's commit: the only one that touched the file up to there).
    press(cx, window, "shift-h");
    wait_until(cx, "the history", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.history_view()
                .is_some_and(|h| h.read(cx).model().entries.len() == 1)
        })
    });
    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| !ws.view_open()));

    // Enter on a hunk selects its commit in the Log.
    run(cx, window, "palette.blame");
    wait_until(cx, "the blame again", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.insight_view()
                .is_some_and(|i| i.read(cx).blame_state().is_some())
        })
    });
    press(cx, window, "n enter");
    assert!(ws.read_with(cx, |ws, _| ws.insight_view().is_none()));
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit()),
        Some(ben)
    );
}

#[gpui_kit::test]
fn lines_not_committed_yet_are_marked_and_have_no_commit_to_show(cx: &mut TestAppContext) {
    let repo = blame_repo();
    std::fs::write(
        repo.root().join("f.txt"),
        "alpha\nBETA\ngamma\ndelta\nepsilon\n",
    )
    .unwrap();
    let (window, ws) = open_log(cx, &repo, 4);
    remember_all(cx, &ws);
    wait_until(cx, "the WIP row", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count() >= 5)
    });
    // The WIP row is the first; its file is the unstaged f.txt.
    ws.update(cx, |ws, cx| ws.log.update(cx, |l, cx| l.select(0, cx)));
    wait_until(cx, "the unstaged file", |cx| {
        ws.update(cx, |ws, cx| {
            ws.right
                .update(cx, |r, cx| r.select_file("f.txt", FileSide::Unstaged, cx));
            ws.right.read(cx).current_file().is_some()
        })
    });
    run(cx, window, "palette.blame");
    wait_until(cx, "the working copy's blame", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.insight_view()
                .is_some_and(|i| i.read(cx).blame_state().is_some())
        })
    });
    let panel = ws
        .read_with(cx, |ws, _| ws.insight_view().cloned())
        .unwrap();
    panel.read_with(cx, |p, _| {
        assert!(p.target().worktree);
        let b = p.blame_state().unwrap();
        assert_eq!(b.hunks.len(), 5);
        assert!(b.hunks[4].uncommitted && !b.hunks[3].uncommitted);
    });
    press(cx, window, "shift-g");
    assert_eq!(cursor(cx, &panel), 4);
    // Enter has no commit to go to and says nothing, as the terminal UI's; Shift+Y says why.
    press(cx, window, "enter");
    assert!(
        ws.read_with(cx, |ws, _| ws.insight_view().is_some()),
        "there is no commit to go to"
    );
    assert!(!notice(cx, &ws).contains("not in a"), "{}", notice(cx, &ws));
    press(cx, window, "shift-y");
    assert!(notice(cx, &ws).contains("not in a"), "{}", notice(cx, &ws));
    // `e` and the palette's Edit are refused on Blame (the terminal UI's rule): Edit opens the file's own
    // bytes, not this view.
    let overlay = gitpoulpi_i18n::msg::file_panel::EDIT_OVERLAY.get();
    press(cx, window, "e");
    assert!(ws.read_with(cx, |ws, _| ws.editor_view().is_none()));
    assert_eq!(notice(cx, &ws), overlay);
    run(cx, window, "palette.edit_in_working_directory");
    assert!(ws.read_with(cx, |ws, _| ws.editor_view().is_none()));
    assert_eq!(notice(cx, &ws), overlay);
    // On the File View, `e` edits the working copy in the built-in editor.
    panel.update(cx, |p, cx| {
        let target = p.target().clone();
        p.retarget(target, Mode::File, cx)
    });
    cx.run_until_parked();
    press(cx, window, "e");
    assert!(ws.read_with(cx, |ws, _| ws.editor_view().is_some()));
    // With the editor open, the palette's Edit is refused: the editor already has the centre.
    run(cx, window, "palette.edit_in_working_directory");
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::file_panel::EDITOR_OPEN.get()
    );
    assert!(ws.read_with(cx, |ws, _| ws.editor_view().is_some()));
}

#[gpui_kit::test]
fn the_file_view_shows_the_file_at_the_commit_and_the_hunk_menu_runs_registry_commands(
    cx: &mut TestAppContext,
) {
    let repo = blame_repo();
    let head = oid_of_head(&repo);
    let (window, ws) = open_log(cx, &repo, 4);
    remember_all(cx, &ws);
    select(cx, &ws, head);
    crate::commit_ops_common::select_commit_file(cx, &ws, "f.txt");
    run(cx, window, "palette.file_view");
    wait_until(cx, "the file view", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.insight_view().is_some_and(|i| i.read(cx).rows() == 4)
        })
    });
    let panel = ws
        .read_with(cx, |ws, _| ws.insight_view().cloned())
        .unwrap();
    assert_eq!(panel.read_with(cx, |p, _| p.mode()), Mode::File);
    assert!(panel.read_with(cx, |p, _| p.blame_state().is_none()));
    // `y` copies the cursor line, `Shift+G` goes to the last one.
    press(cx, window, "shift-g");
    press(cx, window, "y");
    assert_eq!(clipboard(cx).as_deref(), Some("delta"));
    // A Blame command in the File View says what to open first.
    run(cx, window, "file_insight.blame_next");
    assert!(
        notice(cx, &ws).to_lowercase().contains("blame"),
        "{}",
        notice(cx, &ws)
    );
    // Enter goes to the file's commit in the Log.
    press(cx, window, "enter");
    assert!(ws.read_with(cx, |ws, _| ws.insight_view().is_none()));
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit()),
        Some(head)
    );
    let _ = Oid([0; 20]);

    // Blame again; the hunk menu lists the card's rows and a row runs its command.
    crate::commit_ops_common::select_commit_file(cx, &ws, "f.txt");
    run(cx, window, "palette.blame");
    wait_until(cx, "the blame", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.insight_view()
                .is_some_and(|i| i.read(cx).blame_state().is_some())
        })
    });
    let panel = ws
        .read_with(cx, |ws, _| ws.insight_view().cloned())
        .unwrap();
    cx.update_window(window, |_, w, cx| {
        panel.update(cx, |p, cx| {
            p.open_menu(
                1,
                gpui_kit::point(gpui_kit::px(40.0), gpui_kit::px(80.0)),
                w,
                cx,
            )
        })
    })
    .unwrap();
    cx.run_until_parked();
    let labels = panel
        .read_with(cx, |p, cx| p.menu().map(|m| m.read(cx).labels()))
        .expect("the hunk menu is open");
    assert_eq!(labels.len(), 5, "{labels:?}");
    press(cx, window, "escape");
    assert!(panel.read_with(cx, |p, _| p.menu().is_none()));
}

#[gpui_kit::test]
fn a_long_line_is_clipped_at_the_annotation_column_never_drawn_under_it(cx: &mut TestAppContext) {
    let repo = blame_repo();
    let long = "pub fn radius(p: &Planet) -> f32 { let very_long = compute_something(p.mass, p.density, p.spin, p.tilt, p.orbit, p.moons, p.rings, p.name_of_the_planet); very_long }";
    commit_as(
        &repo,
        "Alice Martin",
        "2023-01-01",
        "f.txt",
        &format!("{long}\nBETA\ngamma\ndelta\n"),
        "Alice lengthens alpha",
    );
    let (window, _ws, _panel) = open_blame(cx, &repo);
    let mut vcx = gpui_kit::VisualTestContext::from_window(window, cx);
    let code = vcx.debug_bounds("blame-code-0").expect("the code cell");
    let ann = vcx
        .debug_bounds("blame-ann-0")
        .expect("the annotation cell");
    let text = vcx.debug_bounds("blame-text-0").expect("the code text");
    eprintln!("code {code:?} ann {ann:?} text {text:?}");
    assert!(
        text.right() + gpui_kit::px(6.0) <= ann.left(),
        "the code text {text:?} is drawn under the annotation {ann:?}"
    );
    assert!(
        code.right() <= ann.left() + gpui_kit::px(0.5),
        "code {code:?} runs under the annotation {ann:?}"
    );
}

/// Ctrl+V and Shift+Insert into the "Go to line" prompt keep the digits (`blame_paste`: at most nine).
#[gpui_kit::test]
fn the_go_to_line_prompt_takes_a_paste_of_its_digits(cx: &mut TestAppContext) {
    let repo = blame_repo();
    let (window, _ws, panel) = open_blame(cx, &repo);
    let clip = |cx: &mut TestAppContext, text: &str| {
        cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.into())))
    };
    let text = |cx: &mut TestAppContext| panel.read_with(cx, |p, cx| p.goto_text(cx));
    press(cx, window, "g");
    assert_eq!(text(cx), Some(String::new()));
    clip(cx, "l\r\n2x");
    press(cx, window, "ctrl-v");
    assert_eq!(text(cx), Some("2".into()), "only the digits");
    press(cx, window, "ctrl-a");
    clip(cx, "12345678901234");
    press(cx, window, "shift-insert");
    assert_eq!(
        text(cx),
        Some("123456789".into()),
        "nine digits at most, with Shift+Insert too"
    );
    press(cx, window, "ctrl-a");
    clip(cx, "3");
    press(cx, window, "ctrl-v");
    press(cx, window, "enter");
    assert_eq!(cursor(cx, &panel), 2, "Enter goes to the pasted line");
}

/// A blame longer than the view has its scrollbar on screen without scrolling first, as the terminal
/// UI's (the toolkit's default showed it only while scrolling).
#[gpui_kit::test]
fn a_long_blame_has_its_scrollbar_on_screen(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let long: String = (1..=300).map(|i| format!("line {i}\n")).collect();
    commit_as(&repo, "Ada", "2019-01-01", "g.txt", "g\n", "Ada adds g");
    commit_as(&repo, "Ada", "2020-01-01", "f.txt", &long, "Ada writes f");
    commit_as(
        &repo,
        "Ben",
        "2021-01-01",
        "f.txt",
        &long.replace("line 7\n", "line seven\n"),
        "Ben edits f",
    );
    let (window, _ws, _panel) = open_blame(cx, &repo);
    let area = crate::gesture_common::bounds(cx, window, "insight-body");
    let fills = crate::gesture_common::fills(cx, window);
    assert!(
        crate::gesture_common::scroll_thumb(&fills, area, &[]).is_some(),
        "no scrollbar thumb at the right of {area:?}"
    );
}
