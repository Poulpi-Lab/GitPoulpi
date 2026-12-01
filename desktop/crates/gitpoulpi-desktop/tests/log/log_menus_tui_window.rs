//! The Log's context menus against the terminal UI's, by real right clicks: the title, the rows in order
//! with their glyphs, rules, keys, submenu marks, red and grayed rows, the drill-in with its `Back` row, and a
//! click on a row that runs it.

use crate::log_audit_common;

use gitpoulpi_i18n::msg::{
    menu_ctx, menu_log as m, menu_pill as p, menu_ref, mermaid, undo_safety,
};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::TestAppContext;
use log_audit_common::*;

/// main: initial, add a (tag v1), a side branch, "on main", a merge of side, then a stash and working changes.
fn orbit() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    repo.git(&["tag", "v1"]);
    repo.git(&["checkout", "-q", "-b", "side"]);
    repo.git(&["commit", "-q", "--allow-empty", "-m", "on side"]);
    repo.git(&["checkout", "-q", "-"]);
    repo.git(&["commit", "-q", "--allow-empty", "-m", "on main"]);
    repo.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
    std::fs::write(repo.root().join("a.txt"), "stashed\n").unwrap();
    repo.git(&["stash", "push", "-q", "-m", "stashed work"]);
    std::fs::write(repo.root().join("a.txt"), "wip\n").unwrap();
    repo
}

/// A row's text with its leading glyph, as the terminal UI's `glyph_label`.
fn g(glyph: &str, text: impl std::fmt::Display) -> String {
    format!("{glyph} {text}")
}

fn open_row(cx: &mut TestAppContext, win: &mut Win, ix: usize) {
    close(cx, win);
    let at = message_point(win, ix);
    right_click_at(cx, win, at);
}

fn close(cx: &mut TestAppContext, win: &mut Win) {
    for _ in 0..3 {
        if menu_title(cx, win).is_some() {
            press_key(cx, win, "escape");
        }
    }
}

fn lines(cx: &mut TestAppContext, win: &Win) -> Vec<String> {
    menu_lines(cx, win).expect("a menu is open")
}

/// The commit menu of a commit without refs (`merge`: the refs submenu of a merge commit, grayed rows), in the
/// terminal UI's order (`commit_menu_entries`).
fn commit_rows(merge: Option<&str>) -> Vec<String> {
    let head = "main";
    let why = |label: String, reason: &str| format!("{label} ({reason})");
    let mut rows = vec![
        format!("{}  Ctrl+G y", g("\u{2295}", m::cherry_pick_onto(head))),
        format!("{}  Ctrl+G v", g("\u{21BA}", m::REVERT.get())),
        format!("{} \u{203A}", g("\u{2190}", m::reset_to(head))),
        format!("{}  Ctrl+G e", g("\u{270E}", m::EDIT_MESSAGE.get())),
        format!("{}  Ctrl+G E", g("\u{2710}", m::AMEND.get())),
    ];
    let merge_reason = m::MERGE_NO_PATCH.get();
    let split = g("\u{25D1}", m::SPLIT_COMMIT.get());
    let rebase = g("\u{25C8}", m::REBASE_HERE.get());
    if merge.is_some() {
        rows.push(why(
            split,
            gitpoulpi_i18n::msg::split_ui::REFUSE_MERGE_COMMIT.get(),
        ));
        rows.push(why(rebase, merge_reason));
    } else {
        rows.extend([split, rebase]);
    }
    rows.extend([
        format!("{} \u{203A}", g("\u{21BB}", m::REWRITE_HISTORY.get())),
        "-".into(),
        g("\u{21B3}", m::CREATE_BRANCH_HERE.get()),
        g("\u{25C7}", m::CREATE_TAG_HERE.get()),
        g("\u{25C7}", m::CREATE_ANNOTATED_TAG_HERE.get()),
        g("\u{2713}", m::CHECKOUT_COMMIT.get()),
        g("\u{229E}", m::CREATE_WORKTREE_HERE.get()),
    ]);
    let (patch, to_head) = (
        m::PATCH_FROM_COMMIT.get().to_string(),
        m::patch_to_head(head),
    );
    if merge.is_some() {
        rows.push(why(patch, merge_reason));
        rows.push(why(to_head, merge_reason));
    } else {
        rows.extend([patch, to_head]);
    }
    rows.extend([
        "-".into(),
        g("\u{21BA}", undo_safety::LOST_MENU_ROW.get()),
        g("\u{2398}", m::COPY_COMMIT_LINK.get()),
        format!("{} \u{203A}", g("\u{2398}", menu_ref::COPY.get())),
    ]);
    if let Some(refs) = merge {
        rows.push("-".into());
        rows.push(format!("{refs} \u{203A}"));
    }
    rows
}

#[gpui_kit::test]
fn a_commit_row_opens_the_terminal_uis_menu_titled_with_its_short_id(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, orbit(), 7);
    // "on main": a plain commit without refs.
    open_row(cx, &mut win, 3);
    let id = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).node_texts(cx))
        .into_iter()
        .nth(1)
        .map(|(_, sha, _)| sha)
        .unwrap();
    assert_eq!(
        menu_title(cx, &win).unwrap(),
        id,
        "the short id, nothing else"
    );
    assert_eq!(lines(cx, &win), commit_rows(None));
    let (red, gray) = menu_flags(cx, &win);
    assert_eq!(red, [g("\u{21BA}", m::REVERT.get())], "only Revert is red");
    assert!(gray.is_empty());
    // A submenu drills in: the title grows, the Back row leads, Hard is red, Esc goes back.
    let rows = menu_rows(cx, &win).unwrap();
    let reset = menu_ix(&rows, &g("\u{2190}", m::reset_to("main")));
    click_menu_row(cx, &mut win, reset);
    assert_eq!(
        menu_title(cx, &win).unwrap(),
        format!("{id} \u{203A} {}", g("\u{2190}", m::reset_to("main")))
    );
    assert_eq!(
        lines(cx, &win),
        [
            format!("\u{2039} {}", menu_ctx::BACK.get()),
            m::RESET_SOFT.get().to_string(),
            format!("{}  Ctrl+G R", m::RESET_MIXED.get()),
            m::RESET_HARD.get().to_string(),
        ]
    );
    assert_eq!(menu_flags(cx, &win).0, [m::RESET_HARD.get()]);
    press_key(cx, &mut win, "escape");
    assert_eq!(menu_title(cx, &win).unwrap(), id, "Esc went back one level");
    // The Back row is a row of its own: a click on it goes back too.
    click_menu_row(cx, &mut win, reset);
    let back = bounds(&mut win, "log-menu-back").center();
    click_at(cx, &mut win, back, NO_MODS);
    assert_eq!(menu_title(cx, &win).unwrap(), id);
    close(cx, &mut win);
    assert!(menu_title(cx, &win).is_none());
}

#[gpui_kit::test]
fn a_merge_commit_grays_the_rows_that_cannot_run_with_their_reason_and_a_click_does_nothing(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, orbit(), 7);
    open_row(cx, &mut win, 2);
    assert_eq!(lines(cx, &win), commit_rows(Some("main")));
    let (_, gray) = menu_flags(cx, &win);
    assert_eq!(gray.len(), 4, "{gray:?}");
    // A click on a grayed row is consumed: the menu stays open and nothing ran.
    let rows = menu_rows(cx, &win).unwrap();
    let split = menu_ix(&rows, &g("\u{25D1}", m::SPLIT_COMMIT.get()));
    click_menu_row(cx, &mut win, split);
    assert!(menu_title(cx, &win).is_some(), "still open");
    // The per-ref submenu drills in like Reset does.
    let ref_sub = menu_ix(&rows, "main");
    click_menu_row(cx, &mut win, ref_sub);
    assert!(menu_title(cx, &win).unwrap().contains('\u{203A}'));
    close(cx, &mut win);
}

#[gpui_kit::test]
fn a_commit_menu_row_runs_what_the_terminal_uis_row_runs(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, orbit(), 7);
    open_row(cx, &mut win, 3);
    let rows = menu_rows(cx, &win).unwrap();
    let tag = menu_ix(&rows, &g("\u{25C7}", m::CREATE_TAG_HERE.get()));
    click_menu_row(cx, &mut win, tag);
    assert!(
        menu_title(cx, &win).is_none(),
        "a row that ran closes the menu"
    );
    // Create tag here... names the tag in a box on the commit's row (the terminal UI's inline box).
    let (_, kind) = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).inline_open())
        .expect("the inline box opened");
    assert_eq!(kind, gitpoulpi_desktop::panels::log::InlineKind::Tag);
    assert!(on_screen(&mut win, "log-inline-box"));
}

#[gpui_kit::test]
fn the_wip_row_and_a_stash_row_open_their_own_menus(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, orbit(), 7);
    // The stash row first (a menu open on row 0 would hide row 1): Pop, Apply, a rule, Drop.
    open_row(cx, &mut win, 1);
    assert_eq!(menu_title(cx, &win).unwrap(), "stash@{0}");
    assert_eq!(
        lines(cx, &win),
        [
            format!("{}  Ctrl+G o", g("\u{21A9}", menu_ref::STASH_POP.get())),
            g("\u{2398}", menu_ref::STASH_APPLY.get()),
            "-".into(),
            format!("{}  Ctrl+G d", g("\u{2717}", menu_ref::STASH_DROP.get())),
        ]
    );
    close(cx, &mut win);
    open_row(cx, &mut win, 0);
    assert_eq!(
        menu_title(cx, &win).unwrap(),
        gitpoulpi_i18n::msg::input::WIP_MENU_TITLE.get()
    );
    assert_eq!(
        lines(cx, &win),
        [
            m::WIP_PATCH.get().to_string(),
            m::APPLY_PATCH.get().to_string(),
            "-".into(),
            m::STASH_ALL.get().to_string(),
            m::STAGE_ALL.get().to_string(),
            m::DISCARD_ALL.get().to_string(),
        ]
    );
    assert_eq!(menu_flags(cx, &win).0, [m::DISCARD_ALL.get()]);
    close(cx, &mut win);
}

#[gpui_kit::test]
fn several_selected_commits_open_the_multi_commit_menu(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, orbit(), 7);
    close(cx, &mut win);
    let first = message_point(&mut win, 3);
    click_at(cx, &mut win, first, NO_MODS);
    let second = message_point(&mut win, 5);
    click_at(cx, &mut win, second, CTRL);
    right_click_at(cx, &mut win, second);
    assert_eq!(
        lines(cx, &win),
        [
            g("\u{2295}", m::cherry_pick_many(2, "main")),
            format!("{} \u{203A}", g("\u{21BB}", m::REWRITE_HISTORY.get())),
            format!("{}  Y", g("\u{2398}", mermaid::MENU_COPY.get())),
        ]
    );
    close(cx, &mut win);
}

#[gpui_kit::test]
fn a_branch_pill_and_a_tag_pill_open_the_merged_menus_in_the_terminal_uis_groups(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, orbit(), 7);
    let n = |win: &mut Win| {
        (0..6)
            .filter(|i| on_screen(win, &format!("log-pill-{i}")))
            .count()
    };
    assert!(n(&mut win) >= 3, "main, side and v1 are drawn");
    // The pill menus carry the ref's rows and the commit's, one list.
    let mut seen = Vec::new();
    for i in (0..6).rev() {
        if !on_screen(&mut win, &format!("log-pill-{i}")) {
            continue;
        }
        close(cx, &mut win);
        let at = bounds(&mut win, &format!("log-pill-{i}")).center();
        right_click_at(cx, &mut win, at);
        let title = menu_title(cx, &win).unwrap();
        let rows = lines(cx, &win);
        seen.push(title.clone());
        // The common frame: no rule leads, trails or doubles; the copy, checkout and tag rows are glyphed.
        assert_ne!(rows.first().map(String::as_str), Some("-"), "{title}");
        assert_ne!(rows.last().map(String::as_str), Some("-"), "{title}");
        assert!(
            !rows.windows(2).any(|w| w[0] == "-" && w[1] == "-"),
            "{title}"
        );
        let has = |t: &str| rows.iter().any(|r| r == t);
        assert!(
            has(&g("\u{2398}", p::COPY_BRANCH_NAME.get())),
            "{title}: {rows:?}"
        );
        assert!(
            has(&g("\u{2398}", p::COPY_COMMIT_SHA.get())),
            "{title}: {rows:?}"
        );
        assert!(
            has(&format!("{} \u{203A}", g("\u{2398}", p::COPY_MORE.get()))),
            "{title}"
        );
        assert!(
            has(&format!("{} \u{203A}", g("\u{2713}", p::CHECKOUT.get()))),
            "{title}"
        );
        assert!(
            has(&format!(
                "{} \u{203A}",
                g("\u{229E}", p::WORKTREE_FROM.get())
            )),
            "{title}"
        );
        assert!(has(&g("\u{25C7}", m::CREATE_TAG_HERE.get())), "{title}");
        assert!(has(m::APPLY_PATCH.get()), "{title}");
        if title == "v1" {
            // A tag's own rows after Apply patch: push, annotate, then Delete (red) last of the group.
            let annotate = rows
                .iter()
                .position(|r| r.starts_with("\u{270E} ") && r.contains("v1"))
                .expect("Annotate v1");
            let delete = rows
                .iter()
                .position(|r| r.starts_with("\u{2717} ") && r.contains("v1"))
                .expect("Delete v1");
            assert!(annotate < delete, "{rows:?}");
            assert!(rows[delete + 1] == "-", "Delete ends the group: {rows:?}");
            assert_eq!(menu_flags(cx, &win).0.len(), 2, "Revert and Delete are red");
        } else {
            // A branch: the sync rows lead.
            assert!(
                rows[0].starts_with('\u{21E9}') || rows[0].starts_with('\u{21E7}'),
                "{rows:?}"
            );
        }
    }
    assert!(
        seen.iter().any(|t| t == "v1") && seen.iter().any(|t| t == "side"),
        "{seen:?}"
    );
    close(cx, &mut win);
}

#[gpui_kit::test]
fn the_column_header_opens_the_columns_checklist_over_the_log_and_its_rows_work(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::log_draw as d;
    let mut win = open_drawn(cx, orbit(), 7);
    close(cx, &mut win);
    // Right click the Date header: its own "Fit Date to content" row is there.
    let date = bounds(&mut win, "log-head-4").center();
    right_click_at(cx, &mut win, date);
    assert_eq!(menu_title(cx, &win).unwrap(), d::COLUMNS_TITLE.get());
    assert_eq!(
        lines(cx, &win),
        [
            "[x] Ref".to_string(),
            "[x] Graph".into(),
            format!("[x] Message {}", d::ALWAYS_SHOWN.get()),
            "[x] Author".into(),
            "[x] Date".into(),
            "[ ] Changes".into(),
            "[x] SHA".into(),
            "-".into(),
            format!("[ ] {}", d::COLUMN_MENU_SCROLL.get()),
            d::column_menu_fit("Date"),
            d::COLUMN_MENU_FIT_ALL.get().to_string(),
            d::COLUMN_MENU_RESET.get().to_string(),
        ]
    );
    // Message is listed grayed with no reason beside it, and the title has the close cross.
    assert_eq!(
        menu_flags(cx, &win).1,
        [format!("[x] Message {}", d::ALWAYS_SHOWN.get())]
    );
    assert!(on_screen(&mut win, "log-menu-close"));
    // A box toggles and keeps the chooser open with the box redrawn.
    let rows = menu_rows(cx, &win).unwrap();
    let author = menu_ix(&rows, "[x] Author");
    click_menu_row(cx, &mut win, author);
    assert!(
        lines(cx, &win).contains(&"[ ] Author".to_string()),
        "{:?}",
        lines(cx, &win)
    );
    let shown = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).shown_columns());
    assert!(!shown.contains(&gitpoulpi_app::palette::vocab::log_table::LogColumn::Author));
    // A fit row runs and closes the chooser.
    let rows = menu_rows(cx, &win).unwrap();
    let fit_all = menu_ix(&rows, d::COLUMN_MENU_FIT_ALL.get());
    click_menu_row(cx, &mut win, fit_all);
    assert!(menu_title(cx, &win).is_none());
    // The cross closes it.
    right_click_at(cx, &mut win, date);
    let cross = bounds(&mut win, "log-menu-close").center();
    click_at(cx, &mut win, cross, NO_MODS);
    assert!(menu_title(cx, &win).is_none());
}
