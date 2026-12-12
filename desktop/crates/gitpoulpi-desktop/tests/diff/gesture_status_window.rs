//! The working-changes lists driven by real pointer gestures (press, move, release, right click) on the
//! drawn rows, not by calling the pane's methods: select, range, toggle, hover button, drag between the
//! lists, right-click menu.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::{answer, dialog_open, open, wait_until, CTRL, NONE};
use gesture_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Modifiers, TestAppContext};

type Opened = (AnyWindowHandle, Entity<Workspace>);

/// a.txt, b.txt edited, n.txt new and untracked.
fn dirty() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "a changed\n").unwrap();
    std::fs::write(repo.root().join("b.txt"), "b changed\n").unwrap();
    std::fs::write(repo.root().join("n.txt"), "new\n").unwrap();
    repo
}

fn len(cx: &mut TestAppContext, ws: &Entity<Workspace>, s: StatusSection) -> usize {
    ws.read_with(cx, |ws, cx| ws.right.read(cx).section_len(s))
}

fn open_dirty(cx: &mut TestAppContext, repo: &FixtureRepo, un: usize, st: usize) -> Opened {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let opened = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    let ws = opened.1.clone();
    wait_until(cx, "the working changes", |cx| {
        len(cx, &ws, StatusSection::Unstaged) == un
            && len(cx, &ws, StatusSection::Staged) == st
            && ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_working_changes())
    });
    opened
}

fn staged(repo: &FixtureRepo) -> Vec<String> {
    repo.git(&["diff", "--cached", "--name-only"])
        .lines()
        .map(str::to_string)
        .collect()
}

fn paths(cx: &mut TestAppContext, ws: &Entity<Workspace>, s: StatusSection) -> Vec<String> {
    ws.read_with(cx, |ws, cx| ws.right.read(cx).row_paths(s))
}

/// The WIP row of the Log shows the commit summary as it is typed (the terminal UI's WIP field is the
/// composer's summary): bold in the text colour, and `// WIP` dimmed again once it is emptied.
#[gpui_kit::test]
fn the_wip_row_shows_the_summary_typed_in_the_commit_form(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo, 3, 0);
    assert!(
        !is_bold(cx, window, "log-wip-message"),
        "`// WIP` while empty"
    );
    let p = centre(cx, window, "composer-summary");
    click_at(cx, window, p, NONE);
    {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_input("docs: tidy the notes");
        v.run_until_parked();
    }
    settle(cx, window);
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).wip_text().to_string()),
        "docs: tidy the notes"
    );
    assert!(
        is_bold(cx, window, "log-wip-message"),
        "the summary is bold"
    );
    let skin = window_skin(cx);
    assert_eq!(text_color_of(cx, window, "log-wip-message"), skin.text);
    // Emptied, the placeholder is back.
    for _ in 0.."docs: tidy the notes".len() {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_keystrokes("backspace");
    }
    settle(cx, window);
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).wip_text().to_string()),
        "// WIP"
    );
    assert_eq!(text_color_of(cx, window, "log-wip-message"), skin.muted);
}

fn wip_focused(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) -> bool {
    cx.update_window(window, |_, w, cx| {
        ws.read(cx).log.read(cx).wip_field_focused(w, cx)
    })
    .unwrap()
}

fn log_focused(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) -> bool {
    cx.update_window(window, |_, w, cx| {
        gpui_kit::Focusable::focus_handle(ws.read(cx).log.read(cx), cx).is_focused(w)
    })
    .unwrap()
}

fn summary(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> String {
    ws.read_with(cx, |ws, cx| ws.right.read(cx).summary_text(cx))
}

/// The WIP row's Message cell is a framed field holding the commit summary (the terminal UI's
/// `ComposerField::WipSummary`): a click in it types the summary right there and the right pane's Summary
/// shows it; typed in the right pane, the cell shows it; Esc gives the keyboard back to the graph; `c` in
/// the Log and the palette's "Edit WIP commit message in the Log" are its keyboard twins, and Enter moves on
/// to the description as in the Summary field.
#[gpui_kit::test]
fn the_wip_row_message_cell_is_the_summary_field(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo, 3, 0);
    assert!(
        drawn(cx, window, "log-wip-field"),
        "the WIP row's message is a framed field"
    );
    // At rest the placeholder sits on one line inside the box, however narrow the Message column.
    let (field, text) = (
        bounds(cx, window, "log-wip-field"),
        bounds(cx, window, "log-wip-message"),
    );
    assert!(
        text.size.height <= field.size.height,
        "the placeholder stays on one line in its box: {text:?} in {field:?}"
    );
    assert_wip_field_fills(cx, window, "the default Message column");
    // A click in the cell: its field has the keyboard, and what is typed is the right pane's summary.
    let p = centre(cx, window, "log-wip-field");
    click_at(cx, window, p, NONE);
    settle(cx, window);
    assert!(wip_focused(cx, window, &ws), "the click focuses the cell");
    type_text(cx, window, "feat: typed in the log");
    settle(cx, window);
    assert_eq!(summary(cx, &ws), "feat: typed in the log");
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).wip_text().to_string()),
        "feat: typed in the log"
    );
    // Esc: the keyboard goes back to the graph, the text stays.
    commit_ops_common::press(cx, window, "escape");
    settle(cx, window);
    assert!(!wip_focused(cx, window, &ws), "Esc leaves the cell");
    assert!(
        log_focused(cx, window, &ws),
        "Esc gives the keyboard to the graph"
    );
    assert_eq!(summary(cx, &ws), "feat: typed in the log");
    // Typed in the right pane's Summary: the cell shows it.
    let p = centre(cx, window, "composer-summary");
    click_at(cx, window, p, NONE);
    commit_ops_common::press(cx, window, "end");
    type_text(cx, window, " and the pane");
    settle(cx, window);
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).wip_field_text(cx)),
        "feat: typed in the log and the pane"
    );
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).wip_text().to_string()),
        "feat: typed in the log and the pane"
    );
    assert!(
        is_bold(cx, window, "log-wip-message"),
        "the cell at rest shows the summary, bold"
    );
    // `c` in the Log: the cell again, its caret after the text; typing goes on there.
    commit_ops_common::run(cx, window, "palette.focus_log");
    commit_ops_common::press(cx, window, "c");
    settle(cx, window);
    assert!(
        wip_focused(cx, window, &ws),
        "`c` in the Log focuses the cell"
    );
    type_text(cx, window, "!");
    settle(cx, window);
    assert_eq!(summary(cx, &ws), "feat: typed in the log and the pane!");
    // Enter: on to the description, as from the Summary field.
    commit_ops_common::press(cx, window, "enter");
    settle(cx, window);
    assert!(!wip_focused(cx, window, &ws), "Enter leaves the cell");
    assert!(
        cx.update_window(window, |_, w, cx| ws
            .read(cx)
            .right
            .read(cx)
            .composer_focused(w, cx))
            .unwrap(),
        "Enter moves on to the description"
    );
    // The palette's command: the cell.
    commit_ops_common::run(cx, window, "palette.focus_log");
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::commands::run(
            gitpoulpi_desktop::commands::Command::Palette(
                gitpoulpi_app::palette::PaletteCommand::EditWipMessage,
            ),
            w,
            cx,
        )
    })
    .unwrap();
    settle(cx, window);
    assert!(
        wip_focused(cx, window, &ws),
        "the palette's Edit WIP commit message in the Log focuses the cell"
    );
    // A wide Message column (a wide window: the default layout's Message takes what the other columns leave),
    // then a narrow one: the field fills the cell but the counts in both, and in the narrow one it keeps most
    // of the cell (the counts give way).
    commit_ops_common::press(cx, window, "escape");
    resize(cx, window, 1920.0);
    let wide = bounds(cx, window, "log-wip-message-cell").size.width;
    assert_wip_field_fills(cx, window, "a wide Message column");
    resize(cx, window, 900.0);
    let narrow = bounds(cx, window, "log-wip-message-cell").size.width;
    assert!(
        narrow < wide - gpui_kit::px(40.0),
        "the Message column narrowed: {wide:?} -> {narrow:?}"
    );
    assert_wip_field_fills(cx, window, "a narrow Message column");
    let (field, head) = (
        bounds(cx, window, "log-wip-field"),
        bounds(cx, window, "log-wip-message-cell"),
    );
    assert!(
        // The cell's own padding (px_2 on both sides) aside.
        field.size.width >= (head.size.width - gpui_kit::px(16.0)) * 0.7,
        "in a narrow column the field keeps most of the cell: {field:?} in {head:?}"
    );
}

fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32) {
    let v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(w), gpui_kit::px(900.0)));
    settle(cx, window);
}

/// The WIP field fills the Message cell but the counts after it (the cell's padding and the counts' margin
/// aside): at least the column's width minus the counts.
fn assert_wip_field_fills(cx: &mut TestAppContext, window: AnyWindowHandle, when: &str) {
    let head = bounds(cx, window, "log-wip-message-cell");
    let field = bounds(cx, window, "log-wip-field");
    let counts = bounds(cx, window, "log-wip-counts-message");
    assert!(
        field.origin.x >= head.origin.x && field.right() <= head.right() + gpui_kit::px(1.0),
        "{when}: the field is in the Message cell: {field:?} in {head:?}"
    );
    let slack = gpui_kit::px(28.0); // the cell's px_2 on both sides and the counts' ml_2
    assert!(
        field.size.width + counts.size.width + slack >= head.size.width,
        "{when}: the field fills the Message cell but the counts: field {field:?}, counts {counts:?}, column {head:?}"
    );
}

fn ix_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, s: StatusSection, p: &str) -> usize {
    paths(cx, ws, s)
        .iter()
        .position(|x| x == p)
        .unwrap_or_else(|| panic!("{p} listed"))
}

fn id_of(s: StatusSection) -> &'static str {
    match s {
        StatusSection::Unstaged => "ufiles",
        StatusSection::Staged => "sfiles",
    }
}

fn row(cx: &mut TestAppContext, ws: &Entity<Workspace>, s: StatusSection, p: &str) -> String {
    format!("wip-row-{}-{}", id_of(s), ix_of(cx, ws, s, p))
}

fn selected(cx: &mut TestAppContext, ws: &Entity<Workspace>, s: StatusSection) -> Vec<String> {
    let mut v: Vec<String> = ws
        .read_with(cx, |ws, cx| ws.right.read(cx).selected_paths(s))
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

#[gpui_kit::test]
fn clicking_rows_selects_ctrl_toggles_shift_ranges_and_a_plain_click_opens_the_diff(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo, 3, 0);
    let u = StatusSection::Unstaged;
    let a = row(cx, &ws, u, "a.txt");
    let b = row(cx, &ws, u, "b.txt");
    let n = row(cx, &ws, u, "n.txt");

    let p = centre(cx, window, &a);
    click_at(cx, window, p, CTRL);
    let p = centre(cx, window, &n);
    click_at(cx, window, p, CTRL);
    assert_eq!(selected(cx, &ws, u), ["a.txt", "n.txt"]);
    assert!(!ws.read_with(cx, |ws, _| ws.diff_is_open()));
    // Ctrl+click on a selected row takes it out.
    let p = centre(cx, window, &a);
    click_at(cx, window, p, CTRL);
    assert_eq!(selected(cx, &ws, u), ["n.txt"]);
    // Shift+click takes the range from the anchor.
    let shift = Modifiers {
        shift: true,
        ..NONE
    };
    let p = centre(cx, window, &n);
    click_at(cx, window, p, shift);
    assert_eq!(selected(cx, &ws, u), ["a.txt", "b.txt", "n.txt"]);
    // A plain click starts over and opens that file's diff.
    let p = centre(cx, window, &b);
    click_at(cx, window, p, NONE);
    assert_eq!(selected(cx, &ws, u), ["b.txt"]);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
}

/// The row a plain click lit is the cursor row: lit while the list or the diff it opened has the keyboard,
/// plain once the keyboard goes elsewhere (a tab switch, the summary box), as the terminal UI's Status list.
/// Rows gathered with Ctrl keep their fill.
///
/// Falsified: with every selected row filled (the old look), the row stays lit in the summary box.
#[gpui_kit::test]
fn a_clicked_row_is_lit_only_while_the_list_or_its_diff_has_the_keyboard(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo, 3, 0);
    let u = StatusSection::Unstaged;
    let skin = window_skin(cx);
    let lit = |cx: &mut TestAppContext, sel: &str| {
        let b = bounds(cx, window, sel);
        fills(cx, window).into_iter().any(|p| {
            p.color == skin.selection
                && within(&p.bounds, &b)
                && p.bounds.size.width >= b.size.width * 0.9
        })
    };
    let b = row(cx, &ws, u, "b.txt");
    let p = centre(cx, window, &b);
    click_at(cx, window, p, NONE);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    // The pointer off the rows, so no hover fill stands in for the selection.
    let away = |cx: &mut TestAppContext| {
        let at = centre(cx, window, "composer-summary");
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_mouse_move(at, None, NONE);
        v.run_until_parked();
    };
    away(cx);
    settle(cx, window);
    assert!(
        lit(cx, &b),
        "the clicked row is lit while its diff has the keyboard"
    );
    let p = centre(cx, window, "composer-summary");
    click_at(cx, window, p, NONE);
    settle(cx, window);
    assert!(
        !lit(cx, &b),
        "the keyboard in the summary: the row is plain"
    );
    // Rows gathered with Ctrl keep the fill.
    let a = row(cx, &ws, u, "a.txt");
    let n = row(cx, &ws, u, "n.txt");
    for r in [&a, &n] {
        let p = centre(cx, window, r);
        click_at(cx, window, p, CTRL);
    }
    let p = centre(cx, window, "composer-summary");
    click_at(cx, window, p, NONE);
    away(cx);
    settle(cx, window);
    assert!(lit(cx, &a) && lit(cx, &n), "gathered rows keep the fill");
}

#[gpui_kit::test]
fn the_hover_button_stages_the_row_and_the_staged_one_unstages_it(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo, 3, 0);
    let u = StatusSection::Unstaged;
    let ix = ix_of(cx, &ws, u, "b.txt");
    let btn = centre(cx, window, &format!("wip-row-button-ufiles-{ix}"));
    click_at(cx, window, btn, NONE);
    wait_until(cx, "b.txt staged", |_| staged(&repo) == ["b.txt"]);
    wait_until(cx, "lists follow", |cx| {
        len(cx, &ws, StatusSection::Staged) == 1
    });
    let ix = ix_of(cx, &ws, StatusSection::Staged, "b.txt");
    let btn = centre(cx, window, &format!("wip-row-button-sfiles-{ix}"));
    click_at(cx, window, btn, NONE);
    wait_until(cx, "b.txt unstaged", |_| staged(&repo).is_empty());
}

#[gpui_kit::test]
fn dragging_a_row_with_the_mouse_to_the_other_box_moves_it_and_back(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo, 3, 0);
    let u = StatusSection::Unstaged;
    let r = row(cx, &ws, u, "b.txt");
    let from = centre(cx, window, &r);
    let to = centre(cx, window, "wip-box-staged");
    drag(cx, window, from, to);
    wait_until(cx, "b.txt staged by the drag", |_| {
        staged(&repo) == ["b.txt"]
    });
    wait_until(cx, "lists follow", |cx| {
        len(cx, &ws, StatusSection::Staged) == 1
    });
    let r = row(cx, &ws, StatusSection::Staged, "b.txt");
    let from = centre(cx, window, &r);
    let to = centre(cx, window, "wip-box-unstaged");
    drag(cx, window, from, to);
    wait_until(cx, "b.txt unstaged by the drag", |_| {
        staged(&repo).is_empty()
    });
}

#[gpui_kit::test]
fn dragging_a_multi_selection_moves_all_of_it(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo, 3, 0);
    let u = StatusSection::Unstaged;
    let (a, b) = (row(cx, &ws, u, "a.txt"), row(cx, &ws, u, "b.txt"));
    let p = centre(cx, window, &a);
    click_at(cx, window, p, CTRL);
    let p = centre(cx, window, &b);
    click_at(cx, window, p, CTRL);
    let from = centre(cx, window, &b);
    let to = centre(cx, window, "wip-box-staged");
    drag(cx, window, from, to);
    wait_until(cx, "both staged", |_| staged(&repo) == ["a.txt", "b.txt"]);
}

#[gpui_kit::test]
fn right_click_opens_the_file_menu_and_clicking_stage_stages_the_file(cx: &mut TestAppContext) {
    use gitpoulpi_app::palette::vocab::status_pane::FileContextAction as A;
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo, 3, 0);
    let u = StatusSection::Unstaged;
    let r = row(cx, &ws, u, "b.txt");
    let p = centre(cx, window, &r);
    right_click_at(cx, window, p);
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the right click opened the file menu");
    let labels = menu.read_with(cx, |m, _| m.labels());
    assert!(labels[0].ends_with(A::Stage.label()), "{labels:?}");
    let p = centre(cx, window, "ref-menu-row-0");
    click_at(cx, window, p, NONE);
    wait_until(cx, "staged through the menu", |_| {
        staged(&repo) == ["b.txt"]
    });
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));
}

#[gpui_kit::test]
fn right_click_discard_asks_and_a_click_on_discard_throws_the_change_away(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo, 3, 0);
    let u = StatusSection::Unstaged;
    let r = row(cx, &ws, u, "b.txt");
    let p = centre(cx, window, &r);
    right_click_at(cx, window, p);
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    let labels = menu.read_with(cx, |m, _| m.labels());
    let discard = labels
        .iter()
        .position(|l| l.to_lowercase().contains("discard"))
        .expect("a Discard row");
    let p = centre(cx, window, &format!("ref-menu-row-{discard}"));
    click_at(cx, window, p, NONE);
    assert!(dialog_open(cx, window), "discard asks first");
    answer(cx, window, 0);
    wait_until(cx, "b.txt restored", |_| {
        std::fs::read_to_string(repo.root().join("b.txt")).unwrap() == "b\n"
    });
}

// -- the commit form --------------------------------------------------------------------------------

fn head_subject(repo: &FixtureRepo) -> String {
    repo.git(&["log", "-1", "--format=%s"]).trim().to_string()
}

fn type_text(cx: &mut TestAppContext, window: AnyWindowHandle, text: &str) {
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_input(text);
    v.run_until_parked();
}

#[gpui_kit::test]
fn typing_in_the_form_and_clicking_commit_commits_the_staged_files(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo, 3, 0);
    // Commit is dead (and says why) with nothing staged.
    let blocked = ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_blocker(cx));
    assert!(blocked.is_some());
    let u = StatusSection::Unstaged;
    let r = row(cx, &ws, u, "b.txt");
    let from = centre(cx, window, &r);
    let to = centre(cx, window, "wip-box-staged");
    drag(cx, window, from, to);
    wait_until(cx, "b.txt staged", |_| staged(&repo) == ["b.txt"]);
    wait_until(cx, "the lists follow", |cx| {
        len(cx, &ws, StatusSection::Staged) == 1
    });
    // Click the summary field and type.
    let p = centre(cx, window, "composer-summary");
    click_at(cx, window, p, NONE);
    type_text(cx, window, "fix: change b");
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.right.read(cx).summary_text(cx)),
        "fix: change b"
    );
    let p = centre(cx, window, "composer-commit");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the commit", |_| head_subject(&repo) == "fix: change b");
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.right.read(cx).summary_text(cx)),
        "",
        "the form clears once committed"
    );
}

#[gpui_kit::test]
fn the_amend_and_skip_hooks_boxes_toggle_by_click_and_amend_rewrites_the_last_commit(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo, 3, 0);
    let before = head_subject(&repo);
    let p = centre(cx, window, "composer-amend");
    click_at(cx, window, p, NONE);
    assert!(ws.read_with(cx, |ws, cx| ws.right.read(cx).is_amending()));
    let p = centre(cx, window, "composer-hooks");
    click_at(cx, window, p, NONE);
    assert!(ws.read_with(cx, |ws, cx| ws.right.read(cx).skips_hooks()));
    let p = centre(cx, window, "composer-hooks");
    click_at(cx, window, p, NONE);
    assert!(!ws.read_with(cx, |ws, cx| ws.right.read(cx).skips_hooks()));
    // Amend with the summary typed replaces the last message.
    let p = centre(cx, window, "composer-summary");
    click_at(cx, window, p, NONE);
    type_text(cx, window, "reworded");
    let p = centre(cx, window, "composer-commit");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the amend", |_| head_subject(&repo) == "reworded");
    assert_ne!(before, "reworded");
}

#[gpui_kit::test]
fn the_hash_button_is_a_button_and_reacts_when_clicked(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo, 3, 0);
    let p = centre(cx, window, "composer-issue-ref");
    click_at(cx, window, p, NONE);
    let said = commit_ops_common::notice(cx, &ws);
    assert!(
        !said.is_empty()
            || dialog_open(cx, window)
            || cx
                .update(|cx| gitpoulpi_desktop::commands::picker::current(cx))
                .is_some(),
        "the # button reacted"
    );
}

#[gpui_kit::test]
fn ctrl_space_after_clicking_a_working_file_stages_it(cx: &mut TestAppContext) {
    // The terminal UI: the click opens the file's diff, which then has the keys; Ctrl+Space there is its
    // Space (stage the hunk under the cursor), so a one-hunk file is staged.
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo, 3, 0);
    let b = row(cx, &ws, StatusSection::Unstaged, "b.txt");
    let p = centre(cx, window, &b);
    click_at(cx, window, p, NONE);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    commit_ops_common::press(cx, window, "ctrl-space");
    wait_until(cx, "b.txt staged", |_| staged(&repo) == ["b.txt"]);
}

/// A plain click on a Status file keeps the Status list the focused pane, as the terminal UI's click
/// (`Focus::Status`; the freshly opened diff owns the diff keys, `lists_have_keys == false`): the Unstaged box
/// keeps its focus frame (in `ui.border_focused`, around the box) while the diff it opened has the keys, and
/// loses it once the keyboard goes elsewhere (the summary box).
///
/// Falsified: with the box marked only while the list itself has the keyboard, the frame is gone after the
/// click.
#[gpui_kit::test]
fn a_click_on_a_status_file_keeps_the_status_list_the_focused_pane(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, ws) = open_dirty(cx, &repo, 3, 0);
    let u = StatusSection::Unstaged;
    let skin = window_skin(cx);
    let boxed = |cx: &mut TestAppContext| {
        if !drawn(cx, window, "wip-box-unstaged-focus") {
            return false;
        }
        let title = bounds(cx, window, "wip-box-unstaged-title");
        let frame = bounds(cx, window, "wip-box-unstaged-focus");
        let around = bounds(cx, window, "wip-box-unstaged");
        frame == around
            && fills(cx, window)
                .into_iter()
                .chain(border_lines(cx, window))
                .any(|p| {
                    p.color == skin.border_focused
                        && p.bounds.left() <= title.left()
                        && p.bounds.right() >= title.right()
                        && p.bounds.bottom() <= title.center().y
                        && p.bounds.intersects(&frame)
                })
    };
    let b = row(cx, &ws, u, "b.txt");
    let p = centre(cx, window, &b);
    click_at(cx, window, p, NONE);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    assert!(boxed(cx), "the Status list stays the focused pane");
    let p = centre(cx, window, "composer-summary");
    click_at(cx, window, p, NONE);
    assert!(!boxed(cx), "the keyboard in the summary: the box is plain");
}

/// The text of every row of the diff on show.
fn diff_text(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<String> {
    let pane = ws.read_with(cx, |ws, _| ws.diff.clone());
    (0..pane.read_with(cx, |p, _| p.row_count()))
        .map(|r| {
            pane.read_with(cx, |p, cx| {
                p.row_pieces(r, 0, cx)
                    .into_iter()
                    .map(|(t, ..)| t)
                    .collect::<String>()
            })
        })
        .collect()
}

/// A click on a new untracked text file shows its lines as added, as the terminal UI does, not the
/// "no textual changes" notice of a binary file.
#[gpui_kit::test]
fn a_click_on_an_untracked_text_file_shows_its_lines(cx: &mut TestAppContext) {
    let repo = dirty();
    std::fs::write(
        repo.root().join("n.txt"),
        "db_host = localhost\npassword = example\n",
    )
    .unwrap();
    let (window, ws) = open_dirty(cx, &repo, 3, 0);
    let n = row(cx, &ws, StatusSection::Unstaged, "n.txt");
    let p = centre(cx, window, &n);
    click_at(cx, window, p, NONE);
    wait_until(cx, "the diff of n.txt", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.diff_is_open() && ws.diff.read(cx).title().contains("n.txt")
        })
    });
    wait_until(cx, "its lines", |cx| {
        diff_text(cx, &ws).iter().any(|l| l.contains("db_host"))
    });
    let text = diff_text(cx, &ws).join("\n");
    assert!(text.contains("password = example"), "{text}");
    assert!(!text.contains("no textual changes"), "{text}");
    assert!(
        !ws.read_with(cx, |ws, cx| ws.diff.read(cx).hunk_rows().is_empty()),
        "the added lines make a hunk"
    );
}
