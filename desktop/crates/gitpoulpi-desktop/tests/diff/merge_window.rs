//! Headless tests of the merge conflict view on the real main window: a two-sided conflict resolved by
//! picks and by typing, then Continue completes the merge and Undo takes it back; a delete / modify
//! conflict as a card; the unsaved-changes question; undo inside the view; the file menu's rows. Fixture
//! repositories and a temporary config directory; no visible window.

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_app::merge_view::model::ConflictStatus;
use gitpoulpi_core::domain::OperationState;
use gitpoulpi_desktop::app::{BannerButton, Workspace};
use gitpoulpi_desktop::panels::merge::MergePanel;
use gitpoulpi_i18n::msg;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, EntityInputHandler as _, TestAppContext};

const BASE: &str = "fn one() {}\nfn two() {}\nfn three() {}\nfn four() {}\nfn five() {}\nfn six() {}\nfn seven() {}\n";

fn variant(tag: &str) -> String {
    BASE.replace("fn two()", &format!("fn two_{tag}()"))
        .replace("fn six()", &format!("fn six_{tag}()"))
}

/// main and side change the same two lines of `app.rs` differently; `git merge side` stops on it.
fn conflicting_merge() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("app.rs", BASE, "add app")
        .unwrap()
        .build();
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "side"]);
    git_commit(&repo, "app.rs", &variant("side"), "side edits app");
    repo.git(&["checkout", "-q", &main]);
    git_commit(&repo, "app.rs", &variant("main"), "main edits app");
    assert!(
        repo.try_git(&["merge", "side"]).is_none(),
        "the merge stops on the conflict"
    );
    repo
}

fn open_conflicted(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
) -> (AnyWindowHandle, Entity<Workspace>) {
    let (window, ws) = open_log(cx, repo, 3);
    wait_until(cx, "the stopped merge", |cx| {
        ws.read_with(cx, |ws, cx| {
            matches!(ws.operation(), Some(OperationState::Merge { .. }))
                && ws.right.read(cx).conflict_count() == 1
        })
    });
    (window, ws)
}

fn open_merge(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
) -> Entity<MergePanel> {
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| ws.banner_click(BannerButton::Resolve, w, cx))
    })
    .unwrap();
    wait_until(cx, "the merge view", |cx| {
        ws.read_with(cx, |ws, _| ws.merge_view().is_some() && ws.view_open())
    });
    let panel = ws.read_with(cx, |ws, _| ws.merge_view().cloned()).unwrap();
    for _ in 0..3 {
        // Paint for real: the panes' rows, the Output surface and the header all build from layout.
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
    panel
}

fn output(cx: &mut TestAppContext, panel: &Entity<MergePanel>) -> String {
    panel.read_with(cx, |p, _| p.output_text())
}

fn status(cx: &mut TestAppContext, panel: &Entity<MergePanel>, c: usize) -> Option<ConflictStatus> {
    panel.read_with(cx, |p, _| p.model().status(c))
}

fn disk(repo: &FixtureRepo, file: &str) -> String {
    std::fs::read_to_string(repo.root().join(file)).unwrap()
}

#[gpui_kit::test]
fn picks_resolve_a_two_sided_conflict_then_continue_completes_the_merge_and_undo_takes_it_back(
    cx: &mut TestAppContext,
) {
    let repo = conflicting_merge();
    let head = oid_of_head(&repo);
    let (window, ws) = open_conflicted(cx, &repo);
    // Resolve is the banner's first button and opens the view on the conflicted file.
    let buttons = ws.read_with(cx, |ws, cx| ws.banner_button_labels(cx));
    assert_eq!(buttons[0], msg::merge::BANNER_RESOLVE.get());
    let panel = open_merge(cx, window, &ws);
    assert_eq!(panel.read_with(cx, |p, _| p.model().conflict_count()), 2);
    assert_eq!(status(cx, &panel, 0), Some(ConflictStatus::Unpicked));
    assert!(!panel.read_with(cx, |p, _| p.is_dirty()));

    // Conflict 1: A's side, by the key of the A / B panes. Conflict 2: B's side, by the palette's command.
    press(cx, window, "a");
    assert_eq!(status(cx, &panel, 0), Some(ConflictStatus::Picked));
    press(cx, window, "n");
    assert_eq!(panel.read_with(cx, |p, _| p.model().current()), 1);
    run(cx, window, "merge_sides.take_b");
    assert_eq!(
        output(cx, &panel),
        BASE.replace("fn two()", "fn two_main()")
            .replace("fn six()", "fn six_side()")
    );
    assert!(panel.read_with(cx, |p, _| p.is_dirty()));

    // Save & mark resolved writes the file, stages it, closes the view.
    press(cx, window, "ctrl-s");
    wait_until(cx, "the file resolved", |cx| {
        ws.read_with(cx, |ws, cx| {
            !ws.view_open() && ws.right.read(cx).conflict_count() == 0
        })
    });
    assert_eq!(
        disk(&repo, "app.rs"),
        BASE.replace("fn two()", "fn two_main()")
            .replace("fn six()", "fn six_side()")
    );
    assert!(repo
        .git(&["diff", "--name-only", "--diff-filter=U"])
        .trim()
        .is_empty());

    // The banner offers Continue; the commit form concludes the merge.
    wait_until(cx, "Continue offered", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.banner_button_labels(cx)
                .contains(&msg::merge::BANNER_COMMIT_MERGE.get().to_string())
        })
    });
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| ws.banner_click(BannerButton::Continue, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| {
            ws.right
                .update(cx, |r, cx| r.set_message("Merge side into main", "", w, cx))
        })
    })
    .unwrap();
    run(cx, window, "composer.commit");
    wait_until(cx, "the merge commit", |_| {
        repo.git(&["log", "-1", "--format=%s"]).trim() == "Merge side into main"
    });
    assert_eq!(
        repo.git(&["rev-list", "--parents", "-n1", "HEAD"])
            .split_whitespace()
            .count(),
        3,
        "two parents"
    );
    wait_until(cx, "the banner gone", |cx| {
        ws.read_with(cx, |ws, _| ws.operation().is_none())
    });

    // Undo takes the merge commit back.
    undo(cx, window, &ws);
    wait_until(cx, "HEAD back", |_| oid_of_head(&repo) == head);
}

#[gpui_kit::test]
fn typing_in_the_output_resolves_and_undo_redo_walk_picks_and_typing(cx: &mut TestAppContext) {
    let repo = conflicting_merge();
    let (window, ws) = open_conflicted(cx, &repo);
    let panel = open_merge(cx, window, &ws);
    // Conflict 1 by a pick, then Undo and Redo inside the view (Ctrl+Z / Ctrl+Y).
    run(cx, window, "merge_sides.take_a");
    run(cx, window, "merge.undo");
    assert_eq!(status(cx, &panel, 0), Some(ConflictStatus::Unpicked));
    run(cx, window, "merge.redo");
    assert_eq!(status(cx, &panel, 0), Some(ConflictStatus::Picked));
    assert!(output(cx, &panel).contains("two_main"));

    // Conflict 2 by typing: the Output has the keyboard (Alt+3), the caret is on conflict 2's region.
    press(cx, window, "n");
    run(cx, window, "merge.focus_output");
    assert!(panel.read_with(cx, |p, _| p.focused_pane()
        == gitpoulpi_app::palette::vocab::merge_view::MergePane::Output));
    // Unpicked: the region is empty; the typed line becomes the resolution.
    cx.update_window(window, |_, w, cx| {
        panel.update(cx, |p, cx| {
            p.replace_text_in_range(None, "fn six_mine() {}\n", w, cx)
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(status(cx, &panel, 1), Some(ConflictStatus::Edited));
    assert!(output(cx, &panel).contains("fn six_mine() {}"));
    // Ctrl+Z undoes the typing (the first character is its own step: it equals the one after it, see
    // `ime::insert_str`), Ctrl+Y brings it back; one stack with the picks.
    press(cx, window, "ctrl-z ctrl-z");
    assert_eq!(status(cx, &panel, 1), Some(ConflictStatus::Unpicked));
    assert!(!output(cx, &panel).contains("six_mine"));
    press(cx, window, "ctrl-y ctrl-y");
    assert!(output(cx, &panel).contains("fn six_mine() {}"));

    // Save & mark resolved: the typed text is what lands in the file and the index.
    press(cx, window, "ctrl-s");
    wait_until(cx, "the file resolved", |cx| {
        ws.read_with(cx, |ws, cx| {
            !ws.view_open() && ws.right.read(cx).conflict_count() == 0
        })
    });
    let written = disk(&repo, "app.rs");
    assert!(
        written.contains("fn two_main()") && written.contains("fn six_mine() {}"),
        "{written}"
    );
    assert!(!written.contains("<<<<<<<"));
}

#[gpui_kit::test]
fn a_save_that_leaves_conflicts_empty_asks_first(cx: &mut TestAppContext) {
    let repo = conflicting_merge();
    let (window, ws) = open_conflicted(cx, &repo);
    let panel = open_merge(cx, window, &ws);
    run(cx, window, "merge_sides.take_a");
    // Conflict 2 has nothing picked: Save & mark resolved asks.
    run(cx, window, "merge.save_resolve");
    assert!(dialog_open(cx, window), "unpicked conflicts ask first");
    // "Go to conflict 2" is the second answer: it moves there and writes nothing.
    answer(cx, window, 1);
    assert_eq!(panel.read_with(cx, |p, _| p.model().current()), 1);
    assert!(ws.read_with(cx, |ws, _| ws.view_open()));
    assert!(
        disk(&repo, "app.rs").contains("<<<<<<<"),
        "the file is untouched"
    );
    run(cx, window, "merge.save_resolve");
    answer(cx, window, 0); // Save anyway
    wait_until(cx, "the file resolved", |cx| {
        ws.read_with(cx, |ws, cx| {
            !ws.view_open() && ws.right.read(cx).conflict_count() == 0
        })
    });
}

#[gpui_kit::test]
fn closing_with_unsaved_picks_asks_save_discard_or_cancel(cx: &mut TestAppContext) {
    let repo = conflicting_merge();
    let (window, ws) = open_conflicted(cx, &repo);
    let panel = open_merge(cx, window, &ws);
    // A clean view closes at once.
    press(cx, window, "escape");
    assert!(!ws.read_with(cx, |ws, _| ws.view_open()));
    let panel2 = open_merge(cx, window, &ws);
    drop(panel);
    run(cx, window, "merge_sides.take_both");
    assert!(panel2.read_with(cx, |p, _| p.is_dirty()));
    press(cx, window, "escape");
    assert!(dialog_open(cx, window));
    answer(cx, window, 2); // Cancel
    assert!(ws.read_with(cx, |ws, _| ws.view_open()));
    // Save keeps the file conflicted (the stages stay) but writes the Output, then closes.
    run(cx, window, "palette.merge_close");
    answer(cx, window, 0);
    wait_until(cx, "the view closed", |cx| {
        ws.read_with(cx, |ws, _| !ws.view_open())
    });
    let written = disk(&repo, "app.rs");
    assert!(
        !written.contains("<<<<<<<")
            && written.contains("fn two_main()")
            && written.contains("fn two_side()")
    );
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.right.read(cx).conflict_count()),
        1,
        "still conflicted"
    );
    // Reopened, the file on disk was edited outside the view: the strip offers to continue from it.
    let panel3 = open_merge(cx, window, &ws);
    assert!(matches!(
        panel3.read_with(cx, |p, _| p.strip().cloned()),
        Some(gitpoulpi_desktop::panels::merge::Strip::EditedOutside { .. })
    ));
    run(cx, window, "palette.merge_continue_from_disk");
    assert_eq!(output(cx, &panel3), written);
    assert!(
        panel3.read_with(cx, |p, _| p.is_outside()),
        "picks are off until Start over"
    );
    assert!(panel3.read_with(cx, |p, _| p.strip().is_none()));
    run(cx, window, "palette.merge_close");
    assert!(
        !ws.read_with(cx, |ws, _| ws.view_open()),
        "the loaded text is the disk's: nothing to ask"
    );
    // Discard throws unsaved picks away without writing.
    let _panel4 = open_merge(cx, window, &ws);
    run(cx, window, "palette.merge_start_over");
    run(cx, window, "merge_sides.take_a");
    run(cx, window, "palette.merge_close");
    assert!(dialog_open(cx, window));
    // The terminal UI's buttons, `Save (S)` `Discard (D)` `Cancel (Esc)`, without numbers; `d` discards.
    let labels = cx
        .update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .unwrap()
        .read_with(cx, |v, _| {
            v.spec()
                .choices
                .iter()
                .map(|c| c.label.clone())
                .collect::<Vec<_>>()
        });
    assert_eq!(labels.len(), 3, "{labels:?}");
    assert!(labels[1].ends_with("(D)"), "{labels:?}");
    assert!(labels[2].ends_with("(Esc)"), "{labels:?}");
    press(cx, window, "d");
    assert!(!dialog_open(cx, window), "d answered Discard");
    assert!(!ws.read_with(cx, |ws, _| ws.view_open()));
    assert_eq!(disk(&repo, "app.rs"), written, "nothing was written");
}

/// main deletes `gone.txt`, side edits it: a delete / modify conflict.
fn delete_modify() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("gone.txt", "keep me\nsecond\n", "add gone")
        .unwrap()
        .build();
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "side"]);
    git_commit(
        &repo,
        "gone.txt",
        "keep me\nsecond edited\n",
        "side edits gone",
    );
    repo.git(&["checkout", "-q", &main]);
    repo.git(&["rm", "-q", "gone.txt"]);
    repo.git(&["commit", "-q", "-m", "main deletes gone"]);
    assert!(repo.try_git(&["merge", "side"]).is_none());
    repo
}

#[gpui_kit::test]
fn a_delete_modify_conflict_is_a_card_whose_choices_resolve_the_file(cx: &mut TestAppContext) {
    let repo = delete_modify();
    let (window, ws) = open_conflicted(cx, &repo);
    let panel = open_merge(cx, window, &ws);
    let card = panel
        .read_with(cx, |p, _| p.card().cloned())
        .expect("a card, not three panes");
    assert_eq!(card.headline, msg::merge::CARD_DELETED_IN_A.get());
    let labels: Vec<&str> = card.choices.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            msg::merge::CARD_KEEP_FILE.get(),
            msg::merge::CARD_ACCEPT_DELETE.get()
        ]
    );
    // The terminal UI's card: no text toolbar (no conflict walker, no Take all), the close cross on the
    // title row, the note at the bottom of the view.
    crate::gesture_merge_window::paint(cx, window);
    use crate::gesture_common::{bounds, drawn};
    assert!(
        !drawn(cx, window, "merge-toolbar"),
        "no text toolbar on a card"
    );
    let title = bounds(cx, window, "merge-title-row");
    let close = bounds(cx, window, "merge-close");
    assert!(close.top() >= title.top() && close.bottom() <= title.bottom());
    let note = bounds(cx, window, "merge-card-note");
    let card_box = bounds(cx, window, "merge-card");
    assert!(
        note.bottom() >= card_box.bottom() - gpui_kit::px(40.0),
        "{note:?} {card_box:?}"
    );
    // The card's keys: Shift+D accepts the deletion, which removes the file and the conflict.
    press(cx, window, "shift-d");
    wait_until(cx, "the file resolved", |cx| {
        ws.read_with(cx, |ws, cx| {
            !ws.view_open() && ws.right.read(cx).conflict_count() == 0
        })
    });
    assert!(!repo.root().join("gone.txt").exists());
    // The merge is still to be committed: the banner offers it.
    wait_until(cx, "Continue offered", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.banner_button_labels(cx)
                .contains(&msg::merge::BANNER_COMMIT_MERGE.get().to_string())
        })
    });
}

/// main and side both replace `pic.png` with a different picture: a binary conflict on a picture.
fn picture_conflict() -> FixtureRepo {
    use crate::image_window::png;
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let put = |bytes: Vec<u8>, msg: &str| {
        std::fs::write(repo.root().join("pic.png"), bytes).unwrap();
        repo.git(&["add", "pic.png"]);
        repo.git(&["commit", "-q", "-m", msg]);
    };
    put(png(4, 4, [200, 20, 20]), "add pic");
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "side"]);
    put(png(8, 6, [20, 20, 200]), "side repaints pic");
    repo.git(&["checkout", "-q", &main]);
    put(png(6, 8, [20, 200, 20]), "main repaints pic");
    assert!(repo.try_git(&["merge", "side"]).is_none());
    repo
}

/// A picture conflict is a card, and each side's box shows that side's picture (the terminal's
/// `thumbs::paint`): the daemon's image read per stage, drawn fitted under the side's words.
#[gpui_kit::test]
fn a_picture_conflict_shows_each_sides_picture_in_its_card(cx: &mut TestAppContext) {
    use gitpoulpi_core::domain::ConflictSide;
    use gitpoulpi_desktop::panels::merge::thumbs::Slot;
    let repo = picture_conflict();
    let (window, ws) = open_conflicted(cx, &repo);
    let panel = open_merge(cx, window, &ws);
    assert!(panel.read_with(cx, |p, _| p.card().is_some()), "a card");
    for side in [ConflictSide::Ours, ConflictSide::Theirs, ConflictSide::Base] {
        wait_until(cx, "the picture of a side", |cx| {
            panel.read_with(cx, |p, _| matches!(p.thumb(side), Some(Slot::Ready(_))))
        });
    }
    crate::gesture_common::settle(cx, window);
    for stage in [1, 2, 3] {
        assert!(
            crate::gesture_common::drawn(cx, window, &format!("merge-thumb-{stage}")),
            "the picture box of stage {stage}"
        );
    }
    // The pictures sit inside their side's box, left to right as the sides are (A, B, base).
    let x = |cx: &mut TestAppContext, stage: u8| {
        crate::gesture_common::bounds(cx, window, &format!("merge-thumb-{stage}"))
            .origin
            .x
            .as_f32()
    };
    assert!(x(cx, 2) < x(cx, 3), "A before B");
}

/// main edits `gone.txt`, side deletes it: the other direction.
fn modify_delete() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("gone.txt", "keep me\nsecond\n", "add gone")
        .unwrap()
        .build();
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "side"]);
    repo.git(&["rm", "-q", "gone.txt"]);
    repo.git(&["commit", "-q", "-m", "side deletes gone"]);
    repo.git(&["checkout", "-q", &main]);
    git_commit(
        &repo,
        "gone.txt",
        "keep me\nmain edited\n",
        "main edits gone",
    );
    assert!(repo.try_git(&["merge", "side"]).is_none());
    repo
}

#[gpui_kit::test]
fn accepting_a_deletion_removes_a_file_the_current_side_still_has(cx: &mut TestAppContext) {
    let repo = modify_delete();
    let (window, ws) = open_conflicted(cx, &repo);
    let panel = open_merge(cx, window, &ws);
    let card = panel
        .read_with(cx, |p, _| p.card().cloned())
        .expect("a card");
    assert_eq!(card.headline, msg::merge::CARD_DELETED_IN_B.get());
    run(cx, window, "merge_card.delete");
    wait_until(cx, "the file resolved", |cx| {
        ws.read_with(cx, |ws, cx| {
            !ws.view_open() && ws.right.read(cx).conflict_count() == 0
        })
    });
    assert!(!repo.root().join("gone.txt").exists(), "the deletion won");
}

#[gpui_kit::test]
fn keeping_the_file_of_a_delete_modify_conflict_takes_the_side_that_has_it(
    cx: &mut TestAppContext,
) {
    let repo = delete_modify();
    let (window, ws) = open_conflicted(cx, &repo);
    let _panel = open_merge(cx, window, &ws);
    run(cx, window, "merge_card.keep");
    wait_until(cx, "the file resolved", |cx| {
        ws.read_with(cx, |ws, cx| {
            !ws.view_open() && ws.right.read(cx).conflict_count() == 0
        })
    });
    assert_eq!(disk(&repo, "gone.txt"), "keep me\nsecond edited\n");
}

#[gpui_kit::test]
fn the_file_menu_of_a_conflicted_file_resolves_with_one_side_whole(cx: &mut TestAppContext) {
    let repo = conflicting_merge();
    let (window, ws) = open_conflicted(cx, &repo);
    // Enter on the conflicted row (Open diff) opens the merge view, not a diff.
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.click_row(
                gitpoulpi_app::palette::vocab::status_pane::StatusSection::Unstaged,
                0,
                NONE,
                cx,
            )
        })
    });
    run(cx, window, "status.open_diff");
    wait_until(cx, "the merge view", |cx| {
        ws.read_with(cx, |ws, _| ws.merge_view().is_some())
    });
    run(cx, window, "palette.merge_close");
    assert!(!ws.read_with(cx, |ws, _| ws.view_open()));
    // Take theirs whole: file-level, from the file menu's command.
    run(cx, window, "palette.resolve_conflict_with_theirs");
    wait_until(cx, "the file resolved", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).conflict_count() == 0)
    });
    assert_eq!(disk(&repo, "app.rs"), variant("side"));
}

#[gpui_kit::test]
fn a_narrow_window_shows_the_sides_as_tabs_and_the_menu_of_a_conflicted_file_leads_with_the_merge_view(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_core::domain::FileStatus;
    use gitpoulpi_desktop::ref_target::FileSide;
    use gitpoulpi_desktop::repo_menu::{file_items, FileMenuInput};
    let repo = conflicting_merge();
    let (window, ws) = open_conflicted(cx, &repo);
    // The palette's own entry opens the view on the conflicted file.
    run(cx, window, "palette.open_merge_editor");
    wait_until(cx, "the merge view", |cx| {
        ws.read_with(cx, |ws, _| ws.merge_view().is_some())
    });
    let panel = ws.read_with(cx, |ws, _| ws.merge_view().cloned()).unwrap();
    // Measured in a wide window first (the Refs pane is collapsed for the view).
    resize_and_draw(cx, window, 1600.0, 900.0);
    draw_until(cx, window, "side by side when wide", |cx| {
        !panel.read_with(cx, |p, _| p.is_narrow())
    });
    resize_and_draw(cx, window, 640.0, 700.0);
    draw_until(cx, window, "A and B are tabs at this width", |cx| {
        panel.read_with(cx, |p, _| p.is_narrow())
    });
    // Focus moves A, B, Base, Output in the tabbed order (F6) and picks still work.
    run(cx, window, "merge.next_pane");
    assert_eq!(
        panel.read_with(cx, |p, _| p.focused_pane()),
        gitpoulpi_app::palette::vocab::merge_view::MergePane::B
    );
    run(cx, window, "merge_sides.take_b");
    assert_eq!(status(cx, &panel, 0), Some(ConflictStatus::Picked));

    // The file menu of a conflicted row: the merge view first, the whole-file resolutions after it.
    let labels: Vec<String> = file_items(&FileMenuInput {
        path: "app.rs",
        side: FileSide::Unstaged,
        status: Some(FileStatus::Conflicted),
        lfs: Vec::new(),
        editor_name: None,
        binary: None,
    })
    .iter()
    .map(|i| i.label().to_string())
    .collect();
    // Each row has its glyph in front of the label.
    let has = |text: &str| labels.iter().any(|l| l.ends_with(text));
    assert!(labels[0].ends_with(gitpoulpi_i18n::msg::status_pane::FA_OPEN_MERGE_EDITOR.get()));
    assert!(has(gitpoulpi_i18n::msg::status_pane::FA_RESOLVE_OURS.get()));
    assert!(has(
        gitpoulpi_i18n::msg::status_pane::FA_RESOLVE_THEIRS.get()
    ));
    assert!(
        !has(gitpoulpi_i18n::msg::status_pane::FA_STAGE.get()),
        "plain Stage is left off until the file is resolved"
    );
}

fn resize_and_draw(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32, h: f32) {
    cx.simulate_window_resize(window, gpui_kit::size(gpui_kit::px(w), gpui_kit::px(h)));
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

/// Draws until `done` holds: the layout settles over a few frames (the Refs pane folding away for the
/// view, the file's text arriving), more of them on a loaded machine.
fn draw_until(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    what: &str,
    mut done: impl FnMut(&mut TestAppContext) -> bool,
) {
    wait_until(cx, what, |cx| {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
        done(cx)
    });
}

/// `merge.side_by_side_min_width` sets the width (in the terminal UI's cells) from which A and B are side
/// by side, `0` meaning always; below 40 x 14 cells the view says it is too small and keeps its close
/// cross, as the terminal UI's.
#[gpui_kit::test]
fn the_side_by_side_width_follows_its_setting_and_a_tiny_view_says_it_is_too_small(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_desktop::prefs::PrefsStore;
    // The setting is published process-wide (`merge::install`), and every window start publishes its own:
    // no other test's window may run beside this one.
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = conflicting_merge();
    let (window, ws) = open_conflicted(cx, &repo);
    let panel = open_merge(cx, window, &ws);
    resize_and_draw(cx, window, 1600.0, 900.0);
    draw_until(cx, window, "wide by default", |cx| {
        !panel.read_with(cx, |p, _| p.is_narrow())
    });
    let config = cx
        .update(|cx| PrefsStore::get(cx).paths().map(|p| p.config_file()))
        .unwrap();
    gitpoulpi_config::set_in_file(&config, "merge.side_by_side_min_width", "400").unwrap();
    cx.update(PrefsStore::check);
    wait_until(cx, "the setting", |cx| {
        cx.update(|cx| PrefsStore::get(cx).common().merge.side_by_side_min_width) == 400
    });
    resize_and_draw(cx, window, 1600.0, 900.0);
    draw_until(
        cx,
        window,
        "narrower than 400 cells: one side at a time",
        |cx| panel.read_with(cx, |p, _| p.is_narrow()),
    );
    gitpoulpi_config::set_in_file(&config, "merge.side_by_side_min_width", "0").unwrap();
    cx.update(PrefsStore::check);
    wait_until(cx, "the setting", |cx| {
        cx.update(|cx| PrefsStore::get(cx).common().merge.side_by_side_min_width) == 0
    });
    resize_and_draw(cx, window, 900.0, 700.0);
    draw_until(cx, window, "0: side by side at any width", |cx| {
        !panel.read_with(cx, |p, _| p.is_narrow())
    });
    assert!(!crate::gesture_common::drawn(cx, window, "merge-too-small"));
    resize_and_draw(cx, window, 420.0, 260.0);
    draw_until(
        cx,
        window,
        "too small for either layout: the notice",
        |cx| crate::gesture_common::drawn(cx, window, "merge-too-small"),
    );
    assert!(crate::gesture_common::drawn(cx, window, "merge-close"));
}
