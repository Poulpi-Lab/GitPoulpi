//! Headless tests of the Kanban board on the real main window, against a fake host (no socket, no real
//! config, no token): opening it from the palette, the columns and cards, moving a card with the keyboard
//! and from the list, a refusal that puts the card back, the filters, the card menu, the card's
//! conversation and the way back, the New issue form in a column, and the metadata pickers from a card.

use crate::hosting_common;

use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::board::BoardView;
use gitpoulpi_hosting::IssueState;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use hosting_common::*;

/// A host with two issues: #10 open, #11 closed (so the Open and Closed columns both hold a card).
fn host() -> Host {
    let mut host = Host::new();
    host.issues[1].state = IssueState::Closed;
    host
}

fn board(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Entity<BoardView> {
    ws.read_with(cx, |ws, _| ws.board().cloned())
        .expect("the board is open")
}

fn open_board(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
) -> Entity<BoardView> {
    run(cx, window, "palette.hosting_open_board");
    let b = board(cx, ws);
    wait_until(cx, "the cards", |cx| {
        b.read_with(cx, |b, _| b.model().loaded)
    });
    b
}

/// `(column title, [card numbers])` of every column.
fn layout(cx: &mut TestAppContext, b: &Entity<BoardView>) -> Vec<(String, Vec<u64>)> {
    b.read_with(cx, |b, _| {
        let m = b.model();
        (0..m.columns.len())
            .map(|c| {
                (
                    m.column_title(c),
                    m.cards[c].iter().map(|&i| m.issues[i].number).collect(),
                )
            })
            .collect()
    })
}

fn message(cx: &mut TestAppContext, b: &Entity<BoardView>) -> String {
    b.read_with(cx, |b, _| b.message().unwrap_or_default().to_string())
}

// -- opening and closing ------------------------------------------------------------------------------------------

/// The ISSUES header's Board button opens the board over the whole window, as the terminal UI's full-window
/// `RepoDialog::Board`: no tab bar, no Refs or Changes pane, no toolbar; Esc gives the window back.
/// Falsified: with the board left out of `Workspace::full_window`, the panes and the toolbar stay (red).
#[gpui_kit::test]
fn the_board_button_opens_the_board_over_the_whole_window(cx: &mut TestAppContext) {
    let g =
        |cx: &mut TestAppContext, window, sel: &str| crate::gesture_common::drawn(cx, window, sel);
    let repo = repo();
    let host = host();
    let (window, ws) = open(cx, &repo, &host, true);
    crate::gesture_common::settle(cx, window);
    let at = crate::gesture_common::centre(cx, window, "hosting-board");
    crate::gesture_common::click_at(cx, window, at, Default::default());
    let b = board(cx, &ws);
    wait_until(cx, "the cards", |cx| {
        b.read_with(cx, |b, _| b.model().loaded)
    });
    crate::gesture_common::settle(cx, window);
    for gone in ["pane-refs", "pane-right", "toolbar", "tab-home"] {
        assert!(!g(cx, window, gone), "{gone} is under the board");
    }
    key(cx, window, "escape");
    crate::gesture_common::settle(cx, window);
    assert!(!ws.read_with(cx, |ws, _| ws.board_is_open()));
    for back in ["pane-refs", "toolbar", "tab-home"] {
        assert!(g(cx, window, back), "{back} is back");
    }
}

#[gpui_kit::test]
fn the_board_lists_the_issues_by_column_and_escape_closes_it(cx: &mut TestAppContext) {
    let repo = repo();
    let host = host();
    let (window, ws) = open(cx, &repo, &host, true);
    let b = open_board(cx, window, &ws);
    assert_eq!(
        layout(cx, &b),
        vec![
            ("Open".to_string(), vec![10]),
            ("Closed".to_string(), vec![11])
        ]
    );
    assert!(ws.read_with(cx, |ws, _| ws.board_is_open()));
    // The host was asked for the open issues and the recently closed ones, once each.
    assert!(host.saw("issues g/p Open") >= 1 && host.saw("issues g/p Closed") >= 1);
    // The first card is selected; Escape closes the board and the Log is back.
    assert_eq!(b.read_with(cx, |b, _| b.model().sel_number), Some(10));
    key(cx, window, "escape");
    assert!(!ws.read_with(cx, |ws, _| ws.board_is_open()));
    assert!(ws.read_with(cx, |ws, _| ws.board().is_none()));
}

#[gpui_kit::test]
fn the_palette_says_the_board_is_not_open_and_the_close_command_closes_it(cx: &mut TestAppContext) {
    let repo = repo();
    let host = host();
    let (window, ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.board_refresh");
    assert!(notice(cx, &ws).contains("not open"), "{}", notice(cx, &ws));
    let _b = open_board(cx, window, &ws);
    run(cx, window, "palette.board_close");
    assert!(ws.read_with(cx, |ws, _| ws.board().is_none()));
}

// -- moving cards ----------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn shift_right_moves_the_card_at_once_and_the_host_is_told(cx: &mut TestAppContext) {
    let repo = repo();
    let host = host();
    let (window, ws) = open(cx, &repo, &host, true);
    let b = open_board(cx, window, &ws);
    // The host is slow: the board shows the card in its new column, marked as moving, before it answers.
    host.hold_state
        .store(true, std::sync::atomic::Ordering::SeqCst);
    key(cx, window, "shift-right");
    assert!(layout(cx, &b)[1].1.contains(&10), "{:?}", layout(cx, &b));
    assert!(b.read_with(cx, |b, _| b.model().pending(10).is_some()));
    host.hold_state
        .store(false, std::sync::atomic::Ordering::SeqCst);
    wait_until(cx, "the host to take the move", |_| {
        host.saw("set_issue_state g/p 10 closed=true") == 1
    });
    wait_until(cx, "the answer", |cx| message(cx, &b).contains("moved"));
    assert_eq!(layout(cx, &b)[0].1, Vec::<u64>::new());
    // A move is the host's write: nothing was journaled to undo.
    assert!(!ws.read_with(cx, |ws, _| {
        ws.backend()
            .can_undo_redo(gitpoulpi_core::domain::Direction::Undo)
    }));
    // And back with Shift+Left.
    key(cx, window, "shift-left");
    wait_until(cx, "the move back", |_| {
        host.saw("set_issue_state g/p 10 closed=false") == 1
    });
}

#[gpui_kit::test]
fn a_refused_move_puts_the_card_back_and_says_why(cx: &mut TestAppContext) {
    let repo = repo();
    let mut host = host();
    host.refuse_state = true;
    let (window, ws) = open(cx, &repo, &host, true);
    let b = open_board(cx, window, &ws);
    key(cx, window, "shift-right");
    wait_until(cx, "the refusal", |cx| {
        message(cx, &b).contains("could not move")
    });
    assert_eq!(layout(cx, &b)[0].1, vec![10], "the card snapped back");
    assert!(
        message(cx, &b).contains("the host said no"),
        "{}",
        message(cx, &b)
    );
    // As the terminal UI's `report_problem_as("Hosting request: move issue")`: an Activity Log error entry.
    wait_until(cx, "the Activity entry", |cx| {
        hosting_entry(cx, &ws, "the host said no")
    });
}

#[gpui_kit::test]
fn move_card_to_asks_for_the_column(cx: &mut TestAppContext) {
    let repo = repo();
    let host = host();
    let (window, ws) = open(cx, &repo, &host, true);
    let b = open_board(cx, window, &ws);
    run(cx, window, "palette.board_move_to");
    assert_eq!(chooser_labels(cx).len(), 2);
    choose(cx, window, "Closed");
    wait_until(cx, "the move", |_| {
        host.saw("set_issue_state g/p 10 closed=true") == 1
    });
    wait_until(cx, "the answer", |cx| message(cx, &b).contains("moved"));
    // Move Left: the card is in the last column now, so there is one to its left.
    run(cx, window, "palette.board_move_left");
    wait_until(cx, "the move back", |_| {
        host.saw("set_issue_state g/p 10 closed=false") == 1
    });
}

#[gpui_kit::test]
fn a_drop_on_a_column_moves_the_card_like_the_keyboard_does(cx: &mut TestAppContext) {
    // The drop handler of a column is `move_card`: the same call Shift+Right and "Move to..." end in.
    let repo = repo();
    let host = host();
    let (window, ws) = open(cx, &repo, &host, true);
    let b = open_board(cx, window, &ws);
    b.update(cx, |b, cx| b.move_card(10, 1, cx));
    wait_until(cx, "the move", |_| {
        host.saw("set_issue_state g/p 10 closed=true") == 1
    });
    // Dropping a card on the column it is in changes nothing and asks nothing.
    b.update(cx, |b, cx| b.move_card(10, 1, cx));
    cx.run_until_parked();
    assert_eq!(host.saw("set_issue_state g/p 10"), 1);
    let _ = window;
}

#[gpui_kit::test]
fn a_move_command_with_no_column_that_way_says_so(cx: &mut TestAppContext) {
    let repo = repo();
    let host = host();
    let (window, ws) = open(cx, &repo, &host, true);
    let b = open_board(cx, window, &ws);
    run(cx, window, "palette.board_move_left");
    assert!(
        message(cx, &b).contains("no column in that direction"),
        "{}",
        message(cx, &b)
    );
    assert_eq!(host.saw("set_issue_state"), 0);
}

// -- filters ------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_filters_narrow_the_cards_and_clear_brings_them_back(cx: &mut TestAppContext) {
    let repo = repo();
    let mut host = host();
    host.issues[0].labels = vec!["bug".into()];
    host.issues[0].assignees = vec!["kai".into()];
    let (window, ws) = open(cx, &repo, &host, true);
    let b = open_board(cx, window, &ws);
    run(cx, window, "palette.board_filter_label");
    choose(cx, window, "bug");
    assert_eq!(
        layout(cx, &b).iter().map(|c| c.1.len()).sum::<usize>(),
        1,
        "{:?}",
        layout(cx, &b)
    );
    run(cx, window, "palette.board_filter_assignee");
    assert_eq!(
        chooser_labels(cx),
        vec!["All assignees".to_string(), "kai".to_string()]
    );
    choose(cx, window, "kai");
    run(cx, window, "palette.board_clear_filters");
    assert_eq!(layout(cx, &b).iter().map(|c| c.1.len()).sum::<usize>(), 2);
    // The text filter.
    cx.update_window(window, |_, w, cx| {
        b.update(cx, |b, cx| b.set_search("thing 11", w, cx))
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(layout(cx, &b)[1].1, vec![11]);
    assert!(layout(cx, &b)[0].1.is_empty());
    // Clearing with nothing on says why.
    run(cx, window, "palette.board_clear_filters");
    run(cx, window, "palette.board_clear_filters");
    assert!(message(cx, &b).contains("no filter"), "{}", message(cx, &b));
}

// -- the card ---------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_card_opens_its_conversation_and_back_returns_to_the_board(cx: &mut TestAppContext) {
    let repo = repo();
    let host = host();
    let (window, ws) = open(cx, &repo, &host, true);
    let b = open_board(cx, window, &ws);
    run(cx, window, "palette.board_open_card");
    wait_until(cx, "the conversation", |cx| {
        ws.read_with(cx, |ws, _| ws.item().is_some())
    });
    let item = ws.read_with(cx, |ws, _| ws.item().cloned()).unwrap();
    assert_eq!(item.read_with(cx, |i, _| i.target().key.number), 10);
    assert!(ws.read_with(cx, |ws, _| ws.item_is_open()));
    // Closing the conversation shows the parked board again (Back is for links followed in the view).
    run(cx, window, "palette.item_close");
    assert!(
        ws.read_with(cx, |ws, _| ws.board_is_open()),
        "back to the board"
    );
    assert!(ws.read_with(cx, |ws, _| ws.item().is_none()));
    let _ = b;
}

#[gpui_kit::test]
fn the_card_menu_lists_the_card_rows_and_a_row_runs_its_command(cx: &mut TestAppContext) {
    let repo = repo();
    let host = host();
    let (window, ws) = open(cx, &repo, &host, true);
    let b = open_board(cx, window, &ws);
    cx.update_window(window, |_, w, cx| {
        b.update(cx, |b, cx| b.open_menu(false, None, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
    let rows: Vec<String> = b.read_with(cx, |b, _| {
        b.menu()
            .unwrap()
            .rows
            .iter()
            .map(|r| r.label.clone())
            .collect()
    });
    // In the terminal UI's order (falsified: Move to and Copy reference right after Open).
    let want = [
        "Open",
        "Edit assignees",
        "Edit labels",
        "Set milestone",
        "Move to",
        "Copy reference",
    ];
    assert_eq!(rows.len(), want.len(), "{rows:?}");
    for (row, want) in rows.iter().zip(want) {
        assert!(row.starts_with(want), "{want}: {rows:?}");
    }
    // Down to "Move to..." and Enter: the column chooser opens, the menu is gone.
    for _ in 0..4 {
        key(cx, window, "down");
    }
    key(cx, window, "enter");
    assert!(b.read_with(cx, |b, _| b.menu().is_none()));
    assert_eq!(chooser_labels(cx).len(), 2);
    choose(cx, window, "Closed");
    wait_until(cx, "the move", |_| {
        host.saw("set_issue_state g/p 10 closed=true") == 1
    });
    // The edit-only menu has only the metadata rows; Escape closes a menu without running anything.
    cx.update_window(window, |_, w, cx| {
        b.update(cx, |b, cx| b.open_menu(true, None, w, cx))
    })
    .unwrap();
    let rows: Vec<String> = b.read_with(cx, |b, _| {
        b.menu()
            .unwrap()
            .rows
            .iter()
            .map(|r| r.label.clone())
            .collect()
    });
    assert_eq!(rows.len(), 3, "{rows:?}");
    key(cx, window, "escape");
    assert!(b.read_with(cx, |b, _| b.menu().is_none()));
    assert!(
        ws.read_with(cx, |ws, _| ws.board_is_open()),
        "the menu closed first"
    );
}

#[gpui_kit::test]
fn a_new_issue_starts_in_the_form_and_the_board_reads_the_cards_again(cx: &mut TestAppContext) {
    let repo = repo();
    let host = host();
    let (window, ws) = open(cx, &repo, &host, true);
    let b = open_board(cx, window, &ws);
    let reads = host.saw("issues g/p Open");
    run(cx, window, "palette.board_new_card");
    wait_until(cx, "the form", |cx| {
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some()
    });
    type_into(cx, window, 0, "Board made");
    type_into(cx, window, 1, "first line\nsecond line");
    submit(cx, window);
    wait_until(cx, "the creation", |_| host.saw("create_issue") == 1);
    assert!(
        host.calls()
            .iter()
            .any(|c| c.contains("\"Board made\"") && c.contains("first line\\nsecond line")),
        "{:?}",
        host.calls()
    );
    wait_until(cx, "the board read again", |_| {
        host.saw("issues g/p Open") > reads
    });
    let _ = b;
}

#[gpui_kit::test]
fn column_labels_apply_only_to_a_board_made_of_labels(cx: &mut TestAppContext) {
    let repo = repo();
    let host = host();
    let (window, ws) = open(cx, &repo, &host, true);
    let b = open_board(cx, window, &ws);
    run(cx, window, "palette.board_set_column_labels");
    assert!(
        message(cx, &b).contains("column labels apply only"),
        "{}",
        message(cx, &b)
    );
    assert!(!dialog_open(cx, window));
}

#[gpui_kit::test]
fn set_column_labels_proposes_status_labels_and_saves_the_ordered_list(cx: &mut TestAppContext) {
    let repo = repo();
    let mut host = host();
    host.label_board = true;
    host.labels = vec![
        ("status::todo".into(), "d73a4a".into()),
        ("bug".into(), "d73a4a".into()),
        ("status::doing".into(), "0075ca".into()),
    ];
    host.issues[0].labels = vec!["status::todo".into(), "bug".into()];
    host.issues[1].labels = vec!["status::doing".into()];
    let (window, ws) = open(cx, &repo, &host, true);
    let b = open_board(cx, window, &ws);
    run(cx, window, "palette.board_set_column_labels");
    wait_until(cx, "the form", |cx| {
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some()
    });
    let f = form(cx);
    assert_eq!(
        f.read_with(cx, |f, _| f.spec().title.clone()),
        "Column labels"
    );
    // Nothing is set yet: the labels that look like statuses are proposed, the other ones are not.
    let intro = f.read_with(cx, |f, _| f.spec().intro.join(" "));
    assert!(
        intro.contains("status::todo") && intro.contains("status::doing") && !intro.contains("bug"),
        "{intro}"
    );
    type_into(cx, window, 0, "status::todo,  status::doing , status::todo");
    submit(cx, window);
    wait_until(cx, "the columns", |cx| {
        b.read_with(cx, |b, _| {
            layout_titles(b) == ["Open", "status::todo", "status::doing", "Closed"]
        })
    });
    // The list is kept in the repository's state, in the order typed and without the repeat.
    let state = gitpoulpi_session::RepoState::load(
        &gitpoulpi_link::repo_state_path::repo_state_path(repo.root()),
    )
    .unwrap();
    assert_eq!(state.board_labels, ["status::todo", "status::doing"]);
    // The form starts on the saved list the next time.
    run(cx, window, "palette.board_set_column_labels");
    wait_until(cx, "the form again", |cx| {
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some()
    });
    assert_eq!(
        form(cx).read_with(cx, |f, cx| f.values(cx).texts[0].clone()),
        "status::todo, status::doing"
    );
}

fn layout_titles(b: &BoardView) -> Vec<String> {
    let m = b.model();
    (0..m.columns.len()).map(|c| m.column_title(c)).collect()
}

#[gpui_kit::test]
fn a_card_edits_its_assignees_through_the_picker_and_the_board_reads_again(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let host = host();
    let (window, ws) = open(cx, &repo, &host, true);
    let b = open_board(cx, window, &ws);
    let reads = host.saw("issues g/p Open");
    run(cx, window, "palette.board_edit_assignees");
    let p = cx
        .update(|cx| gitpoulpi_desktop::meta::view::current(cx))
        .expect("the picker");
    wait_until(cx, "the people", |cx| {
        p.read_with(cx, |p, _| !p.labels().is_empty())
    });
    p.update(cx, |p, cx| p.toggle(1, cx));
    cx.update_window(window, |_, w, cx| p.update(cx, |p, cx| p.apply(w, cx)))
        .unwrap();
    wait_until(cx, "the edit", |_| host.saw("update_issue g/p 10") == 1);
    wait_until(cx, "the board read again", |_| {
        host.saw("issues g/p Open") > reads
    });
    assert!(
        message(cx, &b).to_lowercase().contains("assignees"),
        "{}",
        message(cx, &b)
    );
}

#[gpui_kit::test]
fn the_board_ends_with_the_terminals_row_of_key_hints(cx: &mut TestAppContext) {
    use crate::gesture_common as g;
    use gitpoulpi_i18n::msg::board as msg;
    let repo = repo();
    let host = host();
    let (window, ws) = open(cx, &repo, &host, true);
    let b = open_board(cx, window, &ws);
    g::settle(cx, window);
    let pairs = b.read_with(cx, |b, _| b.footer_pairs());
    let keys: Vec<&str> = pairs.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        keys,
        [
            msg::KEY_SHIFT_ARROWS.get(),
            "Enter",
            "e",
            "n",
            "/",
            msg::KEY_ESC.get()
        ]
    );
    assert_eq!(pairs[1].1, msg::HINT_OPEN.get());
    assert_eq!(pairs[5].1, msg::HINT_CLOSE.get());
    // The row is the last one of the board, below the columns.
    assert!(g::drawn(cx, window, "board-footer"));
    let footer = g::bounds(cx, window, "board-footer");
    let columns = g::bounds(cx, window, "board-scroll");
    assert!(footer.origin.y >= columns.origin.y + columns.size.height);
}

/// The title names the issue source by its profile, as the terminal UI's board (`Issue board - corp`), not
/// by the kind of host.
#[gpui_kit::test]
fn the_title_names_the_profile_of_the_issue_source(cx: &mut TestAppContext) {
    let repo = repo();
    let host = host();
    let (window, ws) = open(cx, &repo, &host, true);
    let b = open_board(cx, window, &ws);
    let title = b.read_with(cx, |b, _| b.title());
    assert_eq!(title, gitpoulpi_i18n::msg::board::title("corp"));
}
