//! The WIP right pane and the commit form against the terminal UI's third pane, by real gestures on the
//! drawn elements: the header with its discard button, the Path / Tree row, the two boxes with their bulk
//! buttons, the folder rows (fold arrow, trailing `/`, the count of a folded one), the empty-area and the
//! multi-selection menus, the keys, and the form (rule, options, summary row, counter, commit button).

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::{answer, dialog_open, open, press, wait_until, CTRL, NONE};
use gesture_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::right::{counter_tone, CounterTone};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Modifiers, TestAppContext};

type Opened = (AnyWindowHandle, Entity<Workspace>);

const U: StatusSection = StatusSection::Unstaged;
const S: StatusSection = StatusSection::Staged;

/// docs/design.md, src/planet.rs, src/table.rs and README.md edited, src/notes.rs new and staged.
fn project() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("README.md", "r\n", "add readme")
        .unwrap()
        .commit_file("docs/design.md", "d\n", "add design")
        .unwrap()
        .commit_file("src/planet.rs", "p\n", "add planet")
        .unwrap()
        .commit_file("src/table.rs", "t\n", "add table")
        .unwrap()
        .build();
    let root = repo.root();
    std::fs::write(root.join("README.md"), "r2\n").unwrap();
    std::fs::write(root.join("docs/design.md"), "d2\n").unwrap();
    std::fs::write(root.join("src/planet.rs"), "p2\n").unwrap();
    std::fs::write(root.join("src/table.rs"), "t2\n").unwrap();
    std::fs::write(root.join("src/notes.rs"), "n\n").unwrap();
    repo.git(&["add", "src/notes.rs"]);
    repo
}

fn open_project(cx: &mut TestAppContext, repo: &FixtureRepo) -> Opened {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let opened = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    let ws = opened.1.clone();
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            let r = ws.right.read(cx);
            r.section_len(U) == 4 && r.section_len(S) == 1 && r.shows_working_changes()
        })
    });
    settle(cx, opened.0);
    opened
}

fn right<R>(
    cx: &mut TestAppContext,
    ws: &Entity<Workspace>,
    f: impl FnOnce(&gitpoulpi_desktop::panels::right::RightPanel) -> R,
) -> R {
    ws.read_with(cx, |ws, cx| f(ws.right.read(cx)))
}

fn rows(cx: &mut TestAppContext, ws: &Entity<Workspace>, s: StatusSection) -> Vec<String> {
    right(cx, ws, |r| r.all_row_paths(s))
}

fn sel_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, s: StatusSection, path: &str) -> String {
    let ix = rows(cx, ws, s)
        .iter()
        .position(|p| p == path)
        .unwrap_or_else(|| panic!("{path} is not a row"));
    let id = match s {
        StatusSection::Unstaged => "ufiles",
        StatusSection::Staged => "sfiles",
    };
    format!("wip-row-{id}-{ix}")
}

fn click_row(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    s: StatusSection,
    path: &str,
    m: Modifiers,
) {
    settle(cx, window);
    let sel = sel_of(cx, ws, s, path);
    let p = centre(cx, window, &sel);
    click_at(cx, window, p, m);
}

fn menu_rows(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<String> {
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("a menu is open");
    menu.read_with(cx, |m, _| {
        m.labels()
            .into_iter()
            .filter(|l| !l.is_empty())
            .map(|l| match l.split_once("  ") {
                Some((glyph, rest)) if glyph.chars().count() <= 2 => rest.to_string(),
                _ => l,
            })
            .collect()
    })
}

// -- the header and the Path / Tree row ----------------------------------------------------------------

#[gpui_kit::test]
fn the_header_has_the_discard_button_before_its_title_and_the_button_asks_first(
    cx: &mut TestAppContext,
) {
    let repo = project();
    let (window, _ws) = open_project(cx, &repo);
    let (btn, title) = (
        bounds(cx, window, "discard-all"),
        bounds(cx, window, "wip-title"),
    );
    assert!(
        btn.right() <= title.left(),
        "the discard button is left of the title"
    );
    assert!(
        (btn.center().y - title.center().y).abs() < gpui_kit::px(4.0),
        "one row"
    );
    // The Unstaged box has no discard button of its own: its header carries "Stage all changes" only.
    let boxed = bounds(cx, window, "wip-box-unstaged");
    assert!(
        !boxed.contains(&btn.center()),
        "the discard button is the header's, not the box's"
    );
    let p = centre(cx, window, "discard-all");
    click_at(cx, window, p, NONE);
    assert!(dialog_open(cx, window), "discard asks first");
    answer(cx, window, 1);
    assert_eq!(
        std::fs::read_to_string(repo.root().join("README.md")).unwrap(),
        "r2\n",
        "cancel keeps the change"
    );
}

#[gpui_kit::test]
fn the_discard_button_draws_the_trash_can_icon(cx: &mut TestAppContext) {
    let repo = project();
    let (window, _ws) = open_project(cx, &repo);
    let (btn, icon) = (
        bounds(cx, window, "discard-all"),
        bounds(cx, window, "discard-all-trash"),
    );
    assert!(
        btn.contains(&icon.center()),
        "the trash can is drawn inside the discard button: {btn:?} {icon:?}"
    );
    assert!(
        icon.size.width > gpui_kit::px(0.0) && icon.size.height > gpui_kit::px(0.0),
        "the icon has a size: {icon:?}"
    );
}

#[gpui_kit::test]
fn the_row_under_the_header_is_path_tree_collapse_all_and_view_all_with_tree_the_default(
    cx: &mut TestAppContext,
) {
    let repo = project();
    let (window, ws) = open_project(cx, &repo);
    assert!(
        right(cx, &ws, |r| r.is_tree()),
        "the working changes open in Tree (status_list_mode)"
    );
    // In reading order: left to right, and a row that is too narrow wraps instead of pushing a control out.
    let at: Vec<(f32, f32)> = ["m-path", "m-tree", "collapse-all", "view-all"]
        .iter()
        .map(|s| {
            let b = bounds(cx, window, s);
            (f32::from(b.top()).round(), f32::from(b.left()))
        })
        .collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "reading order: {at:?}");
    assert!(
        !drawn(cx, window, "files-sort"),
        "the working changes have no sort toggle"
    );
    assert!(
        !drawn(cx, window, "lfs-only"),
        "no LFS files, no LFS only box"
    );
    // Path mode: flat, and Collapse all goes away (it is a Tree control).
    let p = centre(cx, window, "m-path");
    click_at(cx, window, p, NONE);
    assert!(!right(cx, &ws, |r| r.is_tree()));
    assert!(!drawn(cx, window, "collapse-all"));
    assert!(rows(cx, &ws, U)
        .iter()
        .all(|p| !["docs", "src"].contains(&p.as_str())));
    let p = centre(cx, window, "m-tree");
    click_at(cx, window, p, NONE);
    assert!(right(cx, &ws, |r| r.is_tree()));
    assert!(drawn(cx, window, "collapse-all"));
}

#[gpui_kit::test]
fn the_boxes_are_titled_with_a_fold_arrow_and_count_and_carry_their_bulk_button_at_the_right(
    cx: &mut TestAppContext,
) {
    let repo = project();
    let (window, ws) = open_project(cx, &repo);
    assert_eq!(
        right(cx, &ws, |r| r.section_title_text(U)),
        "\u{25BE} Unstaged Files (4)"
    );
    assert_eq!(
        right(cx, &ws, |r| r.section_title_text(S)),
        "\u{25BE} Staged Files (1)"
    );
    for (title, bulk) in [
        ("wip-box-unstaged-title", "stage-all"),
        ("wip-box-staged-title", "unstage-all"),
    ] {
        let (t, b) = (bounds(cx, window, title), bounds(cx, window, bulk));
        assert!(t.right() < b.left(), "{bulk} is right of {title}");
        let boxed = bounds(cx, window, title.trim_end_matches("-title"));
        assert!(
            boxed.right() - b.right() < gpui_kit::px(16.0),
            "{bulk} sits at the box's right end"
        );
    }
    // A click on the title folds the box to its header, again opens it.
    let p = centre(cx, window, "wip-box-unstaged-title");
    click_at(cx, window, p, NONE);
    assert!(right(cx, &ws, |r| r.section_collapsed(U)));
    assert_eq!(
        right(cx, &ws, |r| r.section_title_text(U)),
        "\u{25B8} Unstaged Files (4)"
    );
    assert!(
        !drawn(cx, window, "ufiles-area"),
        "a folded box shows no rows"
    );
    click_at(cx, window, p, NONE);
    assert!(!right(cx, &ws, |r| r.section_collapsed(U)));
    // "Stage all changes" does not fold the box (its click stays on the button).
    let p = centre(cx, window, "stage-all");
    click_at(cx, window, p, NONE);
    wait_until(cx, "all staged", |cx| {
        right(cx, &ws, |r| r.section_len(U)) == 0
    });
    assert!(!right(cx, &ws, |r| r.section_collapsed(U)));
}

// -- the rows --------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn tree_rows_are_folders_with_a_fold_arrow_files_below_and_a_folded_folder_counts_its_files(
    cx: &mut TestAppContext,
) {
    let repo = project();
    let (window, ws) = open_project(cx, &repo);
    // A folder before its sibling files (`ui.tree_folders_first`), the files under it indented.
    assert_eq!(
        rows(cx, &ws, U),
        [
            "docs",
            "docs/design.md",
            "src",
            "src/planet.rs",
            "src/table.rs",
            "README.md"
        ]
    );
    assert!(
        drawn(cx, window, "wip-fold-ufiles-0"),
        "a folder row has its fold arrow"
    );
    assert!(
        !drawn(cx, window, "wip-fold-ufiles-1"),
        "a file row has none"
    );
    let (folder, file) = (
        bounds(cx, window, "wip-row-ufiles-2"),
        bounds(cx, window, "wip-row-ufiles-3"),
    );
    assert!(
        file.size.height == folder.size.height,
        "rows have one height"
    );
    // Click on the folder folds it (and shows how many files hide behind it).
    click_row(cx, window, &ws, U, "src", NONE);
    assert_eq!(
        rows(cx, &ws, U),
        ["docs", "docs/design.md", "src", "README.md"]
    );
    assert_eq!(right(cx, &ws, |r| r.row_hidden(U, "src")), Some(2));
    // Each list folds on its own: `src` stays open in Staged.
    assert!(rows(cx, &ws, S).contains(&"src/notes.rs".to_string()));
    // Again unfolds.
    click_row(cx, window, &ws, U, "src", NONE);
    assert_eq!(right(cx, &ws, |r| r.row_hidden(U, "src")), Some(0));
    assert!(rows(cx, &ws, U).contains(&"src/planet.rs".to_string()));
    // Collapse all folds every folder of both lists and turns into Expand all.
    let p = centre(cx, window, "collapse-all");
    click_at(cx, window, p, NONE);
    assert_eq!(rows(cx, &ws, U), ["docs", "src", "README.md"]);
    assert_eq!(rows(cx, &ws, S), ["src"]);
    assert_eq!(right(cx, &ws, |r| r.folded_count()), 3);
    click_at(cx, window, p, NONE);
    assert_eq!(right(cx, &ws, |r| r.folded_count()), 0);
}

#[gpui_kit::test]
fn a_click_opens_the_diff_a_second_click_on_it_goes_back_and_a_double_click_does_not_flip(
    cx: &mut TestAppContext,
) {
    let repo = project();
    let (window, ws) = open_project(cx, &repo);
    click_row(cx, window, &ws, U, "README.md", NONE);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    // The same row again closes it (the terminal UI's `file_row_click`).
    settle(cx, window);
    click_row(cx, window, &ws, U, "README.md", NONE);
    wait_until(cx, "back to the Log", |cx| {
        ws.read_with(cx, |ws, _| !ws.diff_is_open())
    });
    // A double click: the first click opens, the second does nothing (it is not a toggle back).
    settle(cx, window);
    let sel = sel_of(cx, &ws, U, "README.md");
    let p = centre(cx, window, &sel);
    double_click_at(cx, window, p);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    assert!(
        ws.read_with(cx, |ws, _| ws.diff_is_open()),
        "the double click left the diff open"
    );
    // Nothing was staged by it.
    assert_eq!(right(cx, &ws, |r| r.section_len(S)), 1);
}

#[gpui_kit::test]
fn the_hover_button_of_a_folder_stages_the_whole_folder(cx: &mut TestAppContext) {
    let repo = project();
    let (window, ws) = open_project(cx, &repo);
    let ix = rows(cx, &ws, U).iter().position(|p| p == "docs").unwrap();
    settle(cx, window);
    let p = centre(cx, window, &format!("wip-row-button-ufiles-{ix}"));
    click_at(cx, window, p, NONE);
    wait_until(cx, "docs staged", |_| {
        repo.git(&["diff", "--cached", "--name-only"])
            .contains("docs/design.md")
    });
    assert!(!repo
        .git(&["diff", "--cached", "--name-only"])
        .contains("src/planet.rs"));
}

// -- keys --------------------------------------------------------------------------------------------------

fn focus_list(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    s: StatusSection,
) {
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| {
            ws.right.update(cx, |r, cx| r.focus_section(s, w, cx))
        })
    })
    .unwrap();
    cx.run_until_parked();
    settle(cx, window);
}

fn cursor(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<(StatusSection, String)> {
    ws.read_with(cx, |ws, cx| ws.right.read(cx).cursor_target())
}

#[gpui_kit::test]
fn the_arrow_keys_cross_from_one_list_into_the_other_and_left_right_pick_the_list(
    cx: &mut TestAppContext,
) {
    let repo = project();
    let (window, ws) = open_project(cx, &repo);
    // Path mode: Unstaged is four files, Staged one.
    let p = centre(cx, window, "m-path");
    click_at(cx, window, p, NONE);
    focus_list(cx, window, &ws, U);
    let first = cursor(cx, &ws).expect("the cursor landed on a row");
    assert_eq!(first.0, U);
    for _ in 0..3 {
        press(cx, window, "down");
    }
    assert_eq!(
        cursor(cx, &ws).unwrap().0,
        U,
        "still on the last Unstaged row"
    );
    press(cx, window, "down");
    assert_eq!(
        cursor(cx, &ws).unwrap(),
        (S, "src/notes.rs".to_string()),
        "stepping off the end lands in Staged"
    );
    press(cx, window, "up");
    assert_eq!(cursor(cx, &ws).unwrap().0, U, "and back");
    press(cx, window, "right");
    assert_eq!(cursor(cx, &ws).unwrap().0, S, "Right: the Staged list");
    press(cx, window, "left");
    assert_eq!(cursor(cx, &ws).unwrap().0, U, "Left: the Unstaged list");
}

#[gpui_kit::test]
fn enter_folds_the_list_and_space_toggles_the_selection_without_staging(cx: &mut TestAppContext) {
    let repo = project();
    let (window, ws) = open_project(cx, &repo);
    let p = centre(cx, window, "m-path");
    click_at(cx, window, p, NONE);
    focus_list(cx, window, &ws, U);
    press(cx, window, "enter");
    assert!(
        right(cx, &ws, |r| r.section_collapsed(U)),
        "Enter folds the list to its title"
    );
    press(cx, window, "enter");
    assert!(!right(cx, &ws, |r| r.section_collapsed(U)));
    // Space joins rows to the selection (it does not stage).
    press(cx, window, "space down space");
    assert_eq!(right(cx, &ws, |r| r.selected_paths(U).len()), 2);
    assert_eq!(
        right(cx, &ws, |r| r.section_len(S)),
        1,
        "Space did not stage"
    );
}

// -- menus ---------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn right_click_on_the_empty_area_of_each_box_opens_the_terminal_uis_menu(cx: &mut TestAppContext) {
    let repo = project();
    let (window, ws) = open_project(cx, &repo);
    // The box header is outside any row.
    let p = centre(cx, window, "wip-box-unstaged-title");
    right_click_at(cx, window, p);
    assert_eq!(
        menu_rows(cx, &ws),
        [
            "Create file",
            "Stage all changes",
            "Discard all changes...",
            "Open repository folder",
            "Expand all",
            "Collapse all",
        ]
    );
    press(cx, window, "escape");
    let p = centre(cx, window, "wip-box-staged-title");
    right_click_at(cx, window, p);
    assert_eq!(
        menu_rows(cx, &ws),
        [
            "Unstage all changes",
            "Open repository folder",
            "Expand all",
            "Collapse all"
        ]
    );
}

#[gpui_kit::test]
fn right_click_inside_a_multi_selection_opens_the_menu_of_the_selection(cx: &mut TestAppContext) {
    let repo = project();
    let (window, ws) = open_project(cx, &repo);
    let p = centre(cx, window, "m-path");
    click_at(cx, window, p, NONE);
    click_row(cx, window, &ws, U, "README.md", CTRL);
    click_row(cx, window, &ws, U, "src/table.rs", CTRL);
    assert_eq!(right(cx, &ws, |r| r.selected_paths(U).len()), 2);
    let sel = sel_of(cx, &ws, U, "src/table.rs");
    let p = centre(cx, window, &sel);
    right_click_at(cx, window, p);
    let rows = menu_rows(cx, &ws);
    assert_eq!(rows[0], "Stage");
    assert_eq!(rows[1], "Discard changes...");
    assert!(rows.contains(&"Copy file paths".to_string()), "{rows:?}");
    assert!(rows.contains(&"Delete files...".to_string()), "{rows:?}");
    // Stage stages both.
    let p = centre(cx, window, "ref-menu-row-0");
    click_at(cx, window, p, NONE);
    wait_until(cx, "both staged", |_| {
        let s = repo.git(&["diff", "--cached", "--name-only"]);
        s.contains("README.md") && s.contains("src/table.rs")
    });
    wait_until(cx, "lists follow", |cx| {
        right(cx, &ws, |r| r.section_len(U)) == 2
    });
}

// -- the commit form ---------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_form_is_the_options_the_box_with_the_summary_row_and_the_full_width_commit_button(
    cx: &mut TestAppContext,
) {
    let repo = project();
    let (window, _ws) = open_project(cx, &repo);
    let y = |cx: &mut TestAppContext, sel: &str| f32::from(bounds(cx, window, sel).top());
    let (amend, hooks, boxed, commit) = (
        y(cx, "composer-amend"),
        y(cx, "composer-hooks"),
        y(cx, "composer-box"),
        y(cx, "composer-commit"),
    );
    assert!(
        amend < hooks && hooks < boxed && boxed < commit,
        "{amend} {hooks} {boxed} {commit}"
    );
    // The counter and the `#` button are inside the summary row, which is inside the box.
    let (b, row, counter, hash) = (
        bounds(cx, window, "composer-box"),
        bounds(cx, window, "composer-summary"),
        bounds(cx, window, "summary-counter"),
        bounds(cx, window, "composer-issue-ref"),
    );
    assert!(
        b.contains(&row.center())
            && row.contains(&counter.center())
            && row.contains(&hash.center())
    );
    assert!(
        hash.right() <= counter.left(),
        "# comes before the counter, as in the terminal UI"
    );
    // The button is as wide as the box (the pane's width), not a small control.
    let c = bounds(cx, window, "composer-commit");
    assert!(c.size.width >= b.size.width, "full width");
    // No author line, no AI buttons while AI is off.
    assert!(!drawn(cx, window, "author"));
    assert!(!drawn(cx, window, "composer-ai-message"));
    assert!(!drawn(cx, window, "composer-ai-compose"));
}

#[gpui_kit::test]
fn the_counter_counts_down_from_72_and_changes_tone_past_the_limit(cx: &mut TestAppContext) {
    let repo = project();
    let (window, ws) = open_project(cx, &repo);
    assert_eq!(right(cx, &ws, |r| r.counter_text()), "72");
    assert_eq!(right(cx, &ws, |r| r.counter_tone()), CounterTone::Muted);
    let p = centre(cx, window, "composer-summary");
    click_at(cx, window, p, NONE);
    let typed = |cx: &mut TestAppContext, n: usize| {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_input(&"x".repeat(n));
        v.run_until_parked();
    };
    typed(cx, 62);
    assert_eq!(right(cx, &ws, |r| r.counter_text()), "10");
    assert_eq!(
        right(cx, &ws, |r| r.counter_tone()),
        CounterTone::Warning,
        "amber from 10 left"
    );
    typed(cx, 11);
    assert_eq!(right(cx, &ws, |r| r.counter_text()), "-1");
    assert_eq!(
        right(cx, &ws, |r| r.counter_tone()),
        CounterTone::Danger,
        "red past the limit"
    );
    assert_eq!(counter_tone(11), CounterTone::Muted);
}

#[gpui_kit::test]
fn the_commit_button_says_what_is_missing_then_how_many_files_and_ctrl_enter_commits(
    cx: &mut TestAppContext,
) {
    let repo = project();
    let (window, ws) = open_project(cx, &repo);
    let label = |cx: &mut TestAppContext| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_label_text(cx))
    };
    assert_eq!(label(cx), "Enter a commit summary");
    let p = centre(cx, window, "composer-summary");
    click_at(cx, window, p, NONE);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_input("feat: notes");
    v.run_until_parked();
    assert_eq!(label(cx), "Commit changes to 1 file");
    press(cx, window, "ctrl-enter");
    wait_until(cx, "the commit", |_| {
        repo.git(&["log", "-1", "--format=%s"]).trim() == "feat: notes"
    });
}

// -- View all files, LFS, layout -------------------------------------------------------------------------------

#[gpui_kit::test]
fn view_all_files_replaces_the_two_boxes_with_the_whole_tree_and_a_click_opens_a_row(
    cx: &mut TestAppContext,
) {
    let repo = project();
    let (window, ws) = open_project(cx, &repo);
    let p = centre(cx, window, "view-all");
    click_at(cx, window, p, NONE);
    assert!(drawn(cx, window, "wip-all-box"));
    assert!(
        !drawn(cx, window, "wip-box-unstaged"),
        "the boxes give way to the whole tree"
    );
    wait_until(cx, "HEAD's tree", |cx| {
        right(cx, &ws, |r| r.all_list_paths()).contains(&"src/table.rs".to_string())
    });
    let all = right(cx, &ws, |r| r.all_list_paths());
    assert!(
        all.contains(&"src/notes.rs".to_string()),
        "a staged new file is listed too: {all:?}"
    );
    // A click on a changed file opens its diff.
    let ix = all.iter().position(|p| p == "README.md").unwrap();
    let p = centre(cx, window, &format!("wip-all-row-{ix}"));
    click_at(cx, window, p, NONE);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    // Unchecking brings the boxes back.
    let p = centre(cx, window, "view-all");
    click_at(cx, window, p, NONE);
    assert!(drawn(cx, window, "wip-box-unstaged"));
}

#[gpui_kit::test]
fn a_repository_with_lfs_files_offers_lfs_only_tags_the_files_and_warns_when_git_lfs_is_missing(
    cx: &mut TestAppContext,
) {
    let repo = project();
    let (window, ws) = open_project(cx, &repo);
    assert!(!drawn(cx, window, "lfs-only") && !drawn(cx, window, "lfs-banner"));
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.set_lfs(
                ["docs/design.md".to_string()].into(),
                vec![("docs/design.md".to_string(), "you".to_string())],
                Some("Git LFS is not installed".to_string()),
                cx,
            )
        })
    });
    settle(cx, window);
    // The pane is narrow: what does not fit goes behind the `...`, least important first (the terminal UI's
    // rule: LFS only first, then View all files), and the menu of the `...` lists them in the row's order.
    assert!(
        drawn(cx, window, "collapse-all"),
        "Collapse all (more important) still fits"
    );
    assert!(
        !drawn(cx, window, "view-all"),
        "View all files is behind the `...`"
    );
    assert!(
        !drawn(cx, window, "lfs-only"),
        "LFS only is behind the `...`"
    );
    assert!(drawn(cx, window, "wip-more"));
    let at = centre(cx, window, "wip-more");
    click_at(cx, window, at, NONE);
    let rows_now = menu_rows(cx, &ws);
    let km = gitpoulpi_app::keymap::current();
    assert_eq!(
        rows_now,
        vec![
            gitpoulpi_i18n::msg::button_bar::view_all_files(gitpoulpi_app::keymap::paren(
                &km,
                gitpoulpi_app::keymap::Action::StatusViewAllFiles
            )),
            gitpoulpi_i18n::msg::button_bar::lfs_only(gitpoulpi_app::keymap::paren(
                &km,
                gitpoulpi_app::keymap::Action::StatusLfsOnly
            )),
        ]
    );
    press(cx, window, "escape");
    assert!(drawn(cx, window, "lfs-banner"));
    let design = rows(cx, &ws, U)
        .iter()
        .position(|p| p == "docs/design.md")
        .unwrap();
    assert!(
        drawn(cx, window, &format!("wip-lfs-ufiles-{design}")),
        "the LFS tag on the file's row"
    );
    assert!(
        !drawn(cx, window, "wip-lfs-ufiles-0"),
        "a folder row has none"
    );
    // A row runs what the hidden control's own click does: View all files swaps the boxes for the tree.
    let at = centre(cx, window, "wip-more");
    click_at(cx, window, at, NONE);
    let at = centre(cx, window, "ref-menu-row-0");
    click_at(cx, window, at, NONE);
    assert!(drawn(cx, window, "wip-all-box"));
}

#[gpui_kit::test]
fn nothing_leaves_the_pane_at_a_wide_and_a_narrow_window(cx: &mut TestAppContext) {
    let repo = project();
    let (window, _ws) = open_project(cx, &repo);
    for (w, h) in [(1920.0, 1200.0), (1100.0, 700.0)] {
        let v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(gpui_kit::px(w), gpui_kit::px(h)));
        v.run_until_parked();
        settle(cx, window);
        let edge = bounds(cx, window, "wip-box-unstaged").right();
        // A narrow pane folds "View all files" into the header's "..." as the terminal UI does.
        let view_all = if gpui_kit::VisualTestContext::from_window(window, cx)
            .debug_bounds("view-all")
            .is_some()
        {
            "view-all"
        } else {
            "wip-more"
        };
        for sel in [
            "composer-box",
            "composer-commit",
            "wip-controls",
            view_all,
            "composer-amend",
            "stage-all",
        ] {
            let b = bounds(cx, window, sel);
            assert!(
                b.right() <= edge + gpui_kit::px(2.0),
                "{sel} stays inside the pane at {w}x{h}"
            );
            assert!(
                b.bottom() <= gpui_kit::px(h),
                "{sel} stays on screen at {w}x{h}"
            );
        }
        // The rows are never taller than their height: the boxes keep their rows (no overlap of boxes).
        let (u, s) = (
            bounds(cx, window, "wip-box-unstaged"),
            bounds(cx, window, "wip-box-staged"),
        );
        assert!(
            u.bottom() <= s.top() + gpui_kit::px(1.0),
            "the boxes do not overlap at {w}x{h}"
        );
        let c = bounds(cx, window, "composer-box");
        assert!(
            s.bottom() <= c.top() + gpui_kit::px(1.0),
            "the form is below the boxes at {w}x{h}"
        );
    }
}

#[gpui_kit::test]
fn the_folds_are_written_to_the_repository_state_beside_the_terminal_uis(cx: &mut TestAppContext) {
    let repo = project();
    let (window, ws) = open_project(cx, &repo);
    click_row(cx, window, &ws, U, "src", NONE);
    let p = centre(cx, window, "wip-box-staged-title");
    click_at(cx, window, p, NONE);
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    wait_until(cx, "the state file", |_| {
        let folds = gitpoulpi_session::RepoState::load(&path)
            .unwrap_or_default()
            .folds;
        folds.status_folders == ["<unstaged>/src"] && folds.status_sections == ["staged"]
    });
}

#[gpui_kit::test]
fn staging_a_secret_with_the_hover_button_asks_first_cancel_stages_nothing_stage_anyway_does(
    cx: &mut TestAppContext,
) {
    let repo = project();
    std::fs::write(repo.root().join(".env"), "TOKEN=abc\n").unwrap();
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    wait_until(cx, "the working changes", |cx| {
        right(cx, &ws, |r| {
            r.section_len(U) == 5 && r.shows_working_changes()
        })
    });
    settle(cx, window);
    let button = |cx: &mut TestAppContext| {
        let ix = rows(cx, &ws, U).iter().position(|p| p == ".env").unwrap();
        format!("wip-row-button-ufiles-{ix}")
    };
    let b = button(cx);
    let p = centre(cx, window, &b);
    click_at(cx, window, p, NONE);
    wait_until(cx, "the question", |cx| dialog_open(cx, window));
    answer(cx, window, 1);
    settle(cx, window);
    assert!(
        !repo
            .git(&["diff", "--cached", "--name-only"])
            .contains(".env"),
        "Cancel stages nothing"
    );
    let b = button(cx);
    let p = centre(cx, window, &b);
    click_at(cx, window, p, NONE);
    wait_until(cx, "the question again", |cx| dialog_open(cx, window));
    answer(cx, window, 0);
    wait_until(cx, ".env staged", |_| {
        repo.git(&["diff", "--cached", "--name-only"])
            .contains(".env")
    });
}

#[gpui_kit::test]
fn the_whole_tree_list_has_the_terminal_uis_menus_and_gathers_files_with_ctrl_and_shift(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::{pane_menu as pm, status_pane as sp};
    let repo = project();
    let (window, ws) = open_project(cx, &repo);
    let p = centre(cx, window, "view-all");
    click_at(cx, window, p, NONE);
    wait_until(cx, "HEAD's tree", |cx| {
        right(cx, &ws, |r| r.all_list_paths()).contains(&"src/table.rs".to_string())
    });
    settle(cx, window);
    let row = |cx: &mut TestAppContext, path: &str| -> String {
        let ix = right(cx, &ws, |r| r.all_list_paths())
            .iter()
            .position(|p| p == path)
            .unwrap_or_else(|| panic!("{path} is not a row"));
        format!("wip-all-row-{ix}")
    };
    // A folder row: the commit list's folder menu without Create patch (the list is the working tree's).
    let src = row(cx, "src");
    let p = centre(cx, window, &src);
    right_click_at(cx, window, p);
    let rows_now = menu_rows(cx, &ws);
    assert!(
        rows_now.contains(&sp::FO_OPEN.get().to_string()),
        "{rows_now:?}"
    );
    assert!(
        !rows_now.contains(&sp::FO_CREATE_PATCH.get().to_string()),
        "{rows_now:?}"
    );
    assert!(
        rows_now.contains(&sp::FO_CREATE_FILE.get().to_string()),
        "{rows_now:?}"
    );
    press(cx, window, "escape");
    // A changed file: the working-changes file menu (it can stage).
    let readme = row(cx, "README.md");
    let p = centre(cx, window, &readme);
    right_click_at(cx, window, p);
    let rows_now = menu_rows(cx, &ws);
    assert!(
        rows_now.contains(&sp::FA_STAGE.get().to_string()),
        "{rows_now:?}"
    );
    press(cx, window, "escape");
    // Ctrl and Shift gather rows; a right click inside opens the selection's menu, titled by count.
    let table = row(cx, "src/table.rs");
    let p = centre(cx, window, &readme);
    click_at(cx, window, p, NONE);
    let p = centre(cx, window, &table);
    click_at(cx, window, p, CTRL);
    let got = right(cx, &ws, |r| r.all_selected_paths());
    assert_eq!(got.len(), 2, "{got:?}");
    right_click_at(cx, window, p);
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("a menu is open");
    let title = menu.read_with(cx, |m, _| m.title().unwrap_or_default().to_string());
    assert_eq!(title, pm::title_files(2));
    let rows_now = menu_rows(cx, &ws);
    assert!(
        rows_now.contains(&pm::COPY_PATHS.get().to_string()),
        "{rows_now:?}"
    );
    assert!(
        !rows_now.contains(&pm::RESTORE_MANY.get().to_string()),
        "{rows_now:?}"
    );
    press(cx, window, "escape");
    // Escape on the list clears the selection.
    press(cx, window, "escape");
    // A right click under the rows: Create file, the repository folder and the folds.
    let b = bounds(cx, window, "wip-all-box");
    let under = gpui_kit::point(b.center().x, b.bottom() - gpui_kit::px(6.0));
    right_click_at(cx, window, under);
    let rows_now = menu_rows(cx, &ws);
    assert_eq!(
        rows_now,
        vec![
            sp::EMPTY_CREATE_FILE.get().to_string(),
            pm::OPEN_REPO.get().to_string(),
            "Expand all".to_string(),
            "Collapse all".to_string()
        ]
    );
}
