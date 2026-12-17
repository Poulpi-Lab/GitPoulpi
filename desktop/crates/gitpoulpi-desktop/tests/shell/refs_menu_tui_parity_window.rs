//! The Refs pane's menus and gutter against the terminal UI: the rows `ref_menu_entries`,
//! `remote_menu_entries` and the stash menu list, the grayed pull request row with its reason, and the
//! eye / solo gutter in front of each name. Every test does the real gesture (a right click, a click).

use crate::refs_ops_common;

use gitpoulpi_desktop::commands::refs_ops::RefOp;
use gitpoulpi_desktop::ref_target::RefTarget;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Entity, MouseButton, MouseDownEvent, MouseUpEvent,
    Pixels, Point, TestAppContext, VisualTestContext,
};
use refs_ops_common::*;

fn right_click(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    sim(
        cx,
        window,
        MouseDownEvent {
            position: at,
            modifiers: Default::default(),
            button: MouseButton::Right,
            click_count: 1,
            first_mouse: false,
        },
    );
    cx.run_until_parked();
}

fn left_click(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    sim(
        cx,
        window,
        MouseDownEvent {
            position: at,
            modifiers: Default::default(),
            button: MouseButton::Left,
            click_count: 1,
            first_mouse: false,
        },
    );
    sim(
        cx,
        window,
        MouseUpEvent {
            position: at,
            modifiers: Default::default(),
            button: MouseButton::Left,
            click_count: 1,
        },
    );
    cx.run_until_parked();
}

/// The labels of the menu a right click on `target`'s row opened.
fn menu_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<gitpoulpi_desktop::app::Workspace>,
    target: RefTarget,
) -> (Entity<gitpoulpi_desktop::ref_menu::RefMenu>, Vec<String>) {
    let at = row_point(cx, window, ws, target);
    right_click(cx, window, at);
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("a right click opens the menu");
    let labels = menu.read_with(cx, |m, _| m.labels());
    (menu, labels)
}

fn row_of(labels: &[String], needle: &str) -> usize {
    labels
        .iter()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("{needle} in {labels:?}"))
}

#[gpui_kit::test]
fn a_branch_that_cannot_open_a_pull_request_has_the_row_grayed_with_the_reason(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::pull_request as pr;
    let repo = repo();
    repo.git(&["branch", "loose"]);
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);

    // A branch never pushed: "push loose first".
    let (menu, labels) = menu_of(cx, window, &ws, local("loose"));
    let row = row_of(&labels, "pull request");
    assert_eq!(
        menu.read_with(cx, |m, _| m.refusal(row)),
        Some(pr::push_first("loose")),
        "{labels:?}"
    );
    press(cx, window, "escape");

    // A pushed one whose remote is a folder no host can address: the host is not recognized.
    let (menu, labels) = menu_of(cx, window, &ws, local("main"));
    let row = row_of(&labels, "pull request");
    assert_eq!(
        menu.read_with(cx, |m, _| m.refusal(row)),
        Some(pr::HOST_UNKNOWN.get().to_string()),
        "{labels:?}"
    );
    press(cx, window, "escape");
}

#[gpui_kit::test]
fn the_hide_row_wears_the_circled_dot_of_the_terminal_ui(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    let (_, labels) = menu_of(cx, window, &ws, local("topic"));
    let hide = row_of(&labels, "Hide in graph");
    assert!(labels[hide].starts_with('\u{2299}'), "{labels:?}");
    let solo = row_of(&labels, "Solo");
    assert!(labels[solo].starts_with('\u{25C9}'), "{labels:?}");
    press(cx, window, "escape");
}

#[gpui_kit::test]
fn a_stash_menu_is_pop_apply_and_drop_with_nothing_else(cx: &mut TestAppContext) {
    // The terminal UI's `stash_context_menu` (a right click on a STASHES row, as on a Log stash row)
    // drops the Reveal row: Pop, Apply, a rule, Drop.
    let repo = repo();
    dirty(&repo);
    repo.git(&["stash"]);
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    let (_, labels) = menu_of(cx, window, &ws, RefTarget::Stash(0));
    let shown: Vec<&str> = labels
        .iter()
        .filter(|l| !l.is_empty())
        .map(String::as_str)
        .collect();
    assert_eq!(shown.len(), 3, "{labels:?}");
    assert!(shown[0].contains("Pop"), "{labels:?}");
    assert!(shown[1].contains("Apply"), "{labels:?}");
    assert!(shown[2].contains("Drop"), "{labels:?}");
    // The one rule sits after Apply.
    assert_eq!(labels.len(), 4, "{labels:?}");
    assert_eq!(labels[2], "");
    press(cx, window, "escape");
}

#[gpui_kit::test]
fn each_way_to_drop_a_stash_asks_the_terminal_uis_question(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg;
    let repo = repo();
    dirty(&repo);
    repo.git(&["stash"]);
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    // The palette's Stash Drop: the plain question, no undo key (`commands/git.rs`).
    run(cx, window, "palette.stash_drop");
    assert_eq!(question_title(cx), msg::input::drop_stash(0));
    answer(cx, window, 1);
    // The menu's Drop row, clicked: the question says the undo key (`ref_menu/apply.rs`).
    let (_, labels) = menu_of(cx, window, &ws, RefTarget::Stash(0));
    let drop = row_of(&labels, "Drop");
    let id: &'static str = Box::leak(format!("ref-menu-row-{drop}").into_boxed_str());
    let at = VisualTestContext::from_window(window, cx)
        .debug_bounds(id)
        .expect("the Drop row was drawn")
        .center();
    left_click(cx, window, at);
    let key = gitpoulpi_app::keymap::current().shown(gitpoulpi_app::keymap::Action::GlobalUndo);
    assert_eq!(
        question_title(cx),
        msg::menu_ref::confirm_drop_stash(0, key)
    );
    answer(cx, window, 1);
    assert_eq!(stashes(&repo), 1, "cancel keeps it");
}

#[gpui_kit::test]
fn the_default_remote_is_not_offered_to_be_made_the_default(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::remotes as r;
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    let (_, labels) = menu_of(cx, window, &ws, RefTarget::RemoteNode("origin".into()));
    assert!(
        !labels.iter().any(|l| l.contains(r::SET_DEFAULT.get())),
        "origin is the default: {labels:?}"
    );
    // Fetch, rule, two copies, rule, Edit, rule, Hide, Remove: the terminal UI's order.
    let order = [
        "Fetch origin",
        "",
        r::COPY_NAME.get(),
        r::COPY_LINK.get(),
        "",
        "Edit origin",
        "",
        r::HIDE_REMOTE_IN_GRAPH.get(),
        "Remove origin",
    ];
    assert_eq!(labels.len(), order.len(), "{labels:?}");
    for (label, want) in labels.iter().zip(order) {
        assert!(
            label.contains(want) && (want.is_empty() == label.is_empty()),
            "{label:?} vs {want:?} in {labels:?}"
        );
    }
    // The terminal UI's menu rows carry no glyph, so neither do these.
    assert_eq!(labels[7], r::HIDE_REMOTE_IN_GRAPH.get(), "{labels:?}");
    press(cx, window, "escape");
}

/// The gutter cells drawn right now, with their bounds.
fn gutters(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<(usize, Bounds<Pixels>)> {
    let mut v = VisualTestContext::from_window(window, cx);
    let mut out = Vec::new();
    for section in 1..=9usize {
        for ix in 0..12usize {
            let n = section * 1_000_000 + ix;
            let id: &'static str = Box::leak(format!("ref-gutter-{n}").into_boxed_str());
            if let Some(b) = v.debug_bounds(id) {
                out.push((n, b));
            }
        }
    }
    out
}

#[gpui_kit::test]
fn the_gutter_in_front_of_a_name_hides_it_and_while_soloing_solos_it(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    let topic_at = row_point(cx, window, &ws, local("topic"));
    // The cell of the topic row: the one whose middle is nearest the row point.
    let cells = gutters(cx, window);
    assert!(!cells.is_empty(), "the rows have a gutter");
    let (_, cell) = cells
        .into_iter()
        .min_by(|a, b| {
            let d = |c: &Bounds<Pixels>| (c.center().y - topic_at.y - gpui_kit::px(10.0)).abs();
            d(&a.1).partial_cmp(&d(&b.1)).unwrap()
        })
        .unwrap();
    // The gutter sits left of the name.
    let label = {
        let mut v = VisualTestContext::from_window(window, cx);
        (0..12)
            .find_map(|ix| {
                let id: &'static str =
                    Box::leak(format!("ref-label-{}", 1_000_000 + ix).into_boxed_str());
                v.debug_bounds(id)
            })
            .expect("a label")
    };
    assert!(cell.right() <= label.left() + gpui_kit::px(40.0));

    left_click(cx, window, cell.center());
    let hidden = |cx: &mut TestAppContext, t: RefTarget| {
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).hidden_or_solo(&t))
    };
    assert_eq!(hidden(cx, local("topic")), (true, false), "a click hides");
    left_click(cx, window, cell.center());
    assert_eq!(hidden(cx, local("topic")), (false, false), "and shows");

    // Solo owns the gutter while any ref is soloed: a click there solos instead of hiding.
    run_op(cx, window, &ws, RefOp::ToggleSolo, Some(local("main")));
    frames(cx, window, 3);
    assert!(hidden(cx, local("main")).1);
    left_click(cx, window, cell.center());
    assert_eq!(hidden(cx, local("topic")), (false, true), "solo, not hide");
    // The rings are the size of the names' letters (the terminal UI's glyphs fill a cell), not specks.
    // Falsified: the rings at half the size (red).
    frames(cx, window, 3);
    let mut v = VisualTestContext::from_window(window, cx);
    let mark = (0..12)
        .find_map(|ix| {
            let id: &'static str =
                Box::leak(format!("ref-solo-mark-{}", 1_000_000 + ix).into_boxed_str());
            v.debug_bounds(id)
        })
        .expect("a ring is drawn while soloing");
    assert!(
        mark.size.height >= gpui_kit::px(10.0) && mark.size.height <= label.size.height,
        "ring {mark:?} vs name {label:?}"
    );
    assert_eq!(mark.size.width, mark.size.height, "a round ring");
}

/// While soloing, the Log draws only the soloed refs' pills (branches and tags alike), the terminal UI's
/// `refs_for_pills`: on `main`'s commit the tag `v1` and the remote twin `origin/main` are gone. A click
/// on `topic`'s gutter (solo owns it while soloing) brings `topic`'s pill back.
///
/// Falsified: with every ref indexed for the pills again, `v1` stays on `main`'s commit (red).
#[gpui_kit::test]
fn while_soloing_the_log_draws_only_the_soloed_refs_pills(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    let main =
        gitpoulpi_core::domain::Oid::from_hex(repo.git(&["rev-parse", "main"]).trim()).unwrap();
    let topic =
        gitpoulpi_core::domain::Oid::from_hex(repo.git(&["rev-parse", "topic"]).trim()).unwrap();
    let pills = |cx: &mut TestAppContext, oid| {
        ws.read_with(cx, |ws, cx| {
            ws.log
                .read(cx)
                .pills_of(oid)
                .into_iter()
                .map(|p| (p.name, p.combined_remote))
                .collect::<Vec<_>>()
        })
    };
    wait_until(cx, "the tag's pill", |cx| {
        pills(cx, main).iter().any(|(n, _)| n == "v1")
    });
    let topic_at = row_point(cx, window, &ws, local("topic"));
    run_op(cx, window, &ws, RefOp::ToggleSolo, Some(local("main")));
    wait_until(cx, "only main's own pill", |cx| {
        pills(cx, main) == [("main".to_string(), false)]
    });
    assert!(pills(cx, topic).is_empty(), "topic is not soloed");

    // The gutter in front of `topic` (solo owns it while soloing).
    frames(cx, window, 3);
    let (_, cell) = gutters(cx, window)
        .into_iter()
        .min_by(|a, b| {
            let d = |c: &Bounds<Pixels>| (c.center().y - topic_at.y - gpui_kit::px(10.0)).abs();
            d(&a.1).partial_cmp(&d(&b.1)).unwrap()
        })
        .expect("the rows have a gutter");
    left_click(cx, window, cell.center());
    wait_until(cx, "topic's pill", |cx| {
        pills(cx, topic).iter().any(|(n, _)| n == "topic")
    });
}

// -- menu captions and the sections checklist ---------------------------------------------------------

fn title_of(
    cx: &mut TestAppContext,
    ws: &Entity<gitpoulpi_desktop::app::Workspace>,
) -> Option<String> {
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned())?;
    menu.read_with(cx, |m, _| m.title().map(str::to_string))
}

#[gpui_kit::test]
fn every_menu_of_the_pane_carries_the_terminal_uis_caption(cx: &mut TestAppContext) {
    let repo = repo();
    dirty(&repo);
    repo.git(&["stash"]);
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    for (target, want) in [
        (local("topic"), "topic"),
        (RefTarget::Stash(0), "stash@{0}"),
        (RefTarget::RemoteNode("origin".into()), "remote origin"),
        (RefTarget::Tag("v1".into()), "v1"),
    ] {
        let at = row_point(cx, window, &ws, target.clone());
        right_click(cx, window, at);
        assert_eq!(title_of(cx, &ws).as_deref(), Some(want), "{target:?}");
        press(cx, window, "escape");
    }
}

/// The section menu's last row, the way on to the sections checklist.
fn open_checklist_row(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<gitpoulpi_desktop::app::Workspace>,
) {
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    let last = menu.read_with(cx, |m, _| m.labels().len() - 1);
    cx.update_window(window, |_, _, cx| {
        menu.update(cx, |m, cx| m.activate(last, cx))
    })
    .unwrap();
    cx.run_until_parked();
}

/// The point inside the `i`th section header.
fn header_point(cx: &mut TestAppContext, window: AnyWindowHandle, i: usize) -> Point<Pixels> {
    let id: &'static str = Box::leak(format!("sec-head-{i}").into_boxed_str());
    let b = VisualTestContext::from_window(window, cx)
        .debug_bounds(id)
        .expect("the header was drawn");
    Point::new(b.left() + gpui_kit::px(60.0), b.center().y)
}

#[gpui_kit::test]
fn a_section_with_folders_opens_the_fold_menu_and_that_leads_to_the_checklist(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::{sidebar, tree_fold};
    let repo = repo();
    repo.git(&["branch", "feature/x"]);
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    let at = header_point(cx, window, 0);
    right_click(cx, window, at);
    assert_eq!(title_of(cx, &ws).as_deref(), Some("LOCAL"));
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    let labels = menu.read_with(cx, |m, _| m.labels());
    assert_eq!(
        labels,
        vec![
            tree_fold::EXPAND_ALL.get().to_string(),
            tree_fold::COLLAPSE_ALL.get().to_string(),
            String::new(),
            sidebar::SECTION_MAXIMIZE.get().to_string(),
            String::new(),
            sidebar::HIDE_ALL_LOCAL.get().to_string(),
            sidebar::SHOW_ALL_LOCAL.get().to_string(),
            String::new(),
            sidebar::SECTION_MOVE_UP.get().to_string(),
            sidebar::SECTION_MOVE_DOWN.get().to_string(),
            String::new(),
            tree_fold::SECTIONS_MENU.get().to_string(),
        ]
    );
    // The last row opens the checklist where this menu was.
    let (window2, menu2) = (window, menu.clone());
    cx.update_window(window2, |_, _, cx| {
        menu2.update(cx, |m, cx| m.activate(11, cx))
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        title_of(cx, &ws).as_deref(),
        Some(sidebar::SECTIONS_MENU_TITLE.get())
    );
}

#[gpui_kit::test]
fn the_checklist_flips_a_box_in_place_and_stays_open_until_closed(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::sidebar;
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    // No folder in LOCAL: the header's menu is Maximize, Hide all, Show all and the way to the checklist,
    // which is its last row.
    let at = header_point(cx, window, 0);
    right_click(cx, window, at);
    open_checklist_row(cx, window, &ws);
    assert_eq!(
        title_of(cx, &ws).as_deref(),
        Some(sidebar::SECTIONS_MENU_TITLE.get())
    );
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    let labels = menu.read_with(cx, |m, _| m.labels());
    let tags = row_of(&labels, "TAGS");
    assert!(labels[tags].starts_with('\u{2611}'), "{labels:?}");
    assert_eq!(
        labels[labels.len() - 2],
        sidebar::SECTIONS_USE_FOR_ALL.get()
    );
    assert_eq!(labels[labels.len() - 1], sidebar::SECTIONS_RESET.get());
    let before = ws.read_with(cx, |ws, cx| ws.refs.read(cx).section_titles().len());

    // A click on the box: TAGS goes away, the menu stays open and shows the empty box.
    cx.update_window(window, |_, _, cx| {
        menu.update(cx, |m, cx| m.activate(tags, cx))
    })
    .unwrap();
    cx.run_until_parked();
    assert!(
        ws.read_with(cx, |ws, _| ws.ref_menu().is_some()),
        "stays open"
    );
    let labels = menu.read_with(cx, |m, _| m.labels());
    assert!(labels[tags].starts_with('\u{2610}'), "{labels:?}");
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).section_titles().len()),
        before - 1
    );

    // Reset to default: the box is checked again, still open.
    let reset = labels.len() - 1;
    cx.update_window(window, |_, _, cx| {
        menu.update(cx, |m, cx| m.activate(reset, cx))
    })
    .unwrap();
    cx.run_until_parked();
    let labels = menu.read_with(cx, |m, _| m.labels());
    assert!(labels[tags].starts_with('\u{2611}'), "{labels:?}");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_some()));
    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));
}

#[gpui_kit::test]
fn the_last_shown_section_is_a_row_that_cannot_be_unchecked(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::log_draw;
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    let at = header_point(cx, window, 0);
    right_click(cx, window, at);
    open_checklist_row(cx, window, &ws);
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    // Uncheck every box but one, from the top: the last one left turns into "always shown".
    for _ in 0..8 {
        let labels = menu.read_with(cx, |m, _| m.labels());
        let Some(ix) = labels
            .iter()
            .position(|l| l.starts_with('\u{2611}') && !l.contains(log_draw::ALWAYS_SHOWN.get()))
        else {
            break;
        };
        cx.update_window(window, |_, _, cx| {
            menu.update(cx, |m, cx| m.activate(ix, cx))
        })
        .unwrap();
        cx.run_until_parked();
    }
    let labels = menu.read_with(cx, |m, _| m.labels());
    let shown: Vec<&String> = labels
        .iter()
        .filter(|l| l.starts_with('\u{2611}'))
        .collect();
    assert_eq!(shown.len(), 1, "{labels:?}");
    assert!(
        shown[0].contains(log_draw::ALWAYS_SHOWN.get()),
        "{labels:?}"
    );
    let ix = labels.iter().position(|l| l == shown[0]).unwrap();
    assert!(menu.read_with(cx, |m, _| m.refusal(ix)).is_some());
}

#[gpui_kit::test]
fn a_right_click_outside_the_sections_opens_the_checklist(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::sidebar;
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    // The sections fill the pane down to its bottom: outside every section is the pane's title row.
    let title = VisualTestContext::from_window(window, cx)
        .debug_bounds("refs-header")
        .expect("the title row was drawn");
    right_click(
        cx,
        window,
        Point::new(title.left() + gpui_kit::px(20.0), title.center().y),
    );
    assert_eq!(
        title_of(cx, &ws).as_deref(),
        Some(sidebar::SECTIONS_MENU_TITLE.get())
    );
}

#[gpui_kit::test]
fn the_tag_delete_dialog_explains_the_first_row_under_the_choices(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::dialogs;
    use gitpoulpi_i18n::msg::tag_where as t;
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, RefTarget::Tag("v1".into()));
    run(cx, window, "palette.push_selected_tag");
    wait_until(cx, "the sidebar to know the tag is on the remote", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs.read(cx).snapshot().tag_place("v1").remotes == vec!["origin".to_string()]
        })
    });
    run(cx, window, "git_prefix.delete_ref");
    assert!(dialog_open(cx, window));
    let q = cx.update(|cx| dialogs::current(cx)).unwrap();
    let details: Vec<Option<String>> = q.read_with(cx, |q, _| {
        q.spec().choices.iter().map(|c| c.detail.clone()).collect()
    });
    assert_eq!(details[0], Some(t::detail_local("origin")), "{details:?}");
    assert_eq!(details[1], Some(t::detail_remote("origin")), "{details:?}");
    assert_eq!(details[2], Some(t::detail_both("origin")), "{details:?}");
}

#[gpui_kit::test]
fn the_tag_delete_dialog_is_a_vertical_list_the_pointer_selects_in(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::dialogs;
    use gpui_kit::{Modifiers, VisualTestContext};
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, RefTarget::Tag("v1".into()));
    run(cx, window, "palette.push_selected_tag");
    wait_until(cx, "the sidebar to know the tag is on the remote", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs.read(cx).snapshot().tag_place("v1").remotes == vec!["origin".to_string()]
        })
    });
    run(cx, window, "git_prefix.delete_ref");
    frames(cx, window, 3);
    let q = cx.update(|cx| dialogs::current(cx)).unwrap();
    assert_eq!(q.read_with(cx, |q, _| q.highlighted()), Some(0));
    let mut v = VisualTestContext::from_window(window, cx);
    let rows: Vec<_> = (0..3)
        .map(|i| {
            v.debug_bounds(Box::leak(format!("choice-{i}").into_boxed_str()))
                .expect("a row was drawn")
        })
        .collect();
    assert!(
        rows[1].top() >= rows[0].bottom() && rows[2].top() >= rows[1].bottom(),
        "one row under the other: {rows:?}"
    );
    assert_eq!(rows[0].size.width, rows[2].size.width, "full-width rows");
    v.simulate_mouse_move(rows[2].center(), None, Modifiers::default());
    v.run_until_parked();
    assert_eq!(
        q.read_with(&v, |q, _| q.highlighted()),
        Some(2),
        "the pointer over a row selects it"
    );
}

#[gpui_kit::test]
fn the_palette_delete_from_remote_starts_on_the_remote_row(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::dialogs;
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, RefTarget::Tag("v1".into()));
    run(cx, window, "palette.push_selected_tag");
    wait_until(cx, "the sidebar to know the tag is on the remote", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs.read(cx).snapshot().tag_place("v1").remotes == vec!["origin".to_string()]
        })
    });
    run(cx, window, "palette.delete_selected_tag_from_remote");
    let q = cx.update(|cx| dialogs::current(cx)).unwrap();
    assert_eq!(q.read_with(cx, |q, _| q.highlighted()), Some(1));
}
