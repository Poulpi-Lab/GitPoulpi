//! Headless tests of the item view (the conversation of an issue or a request) on the real main window,
//! against a fake host: opening, the description and timeline, Load older, reply, quote, new comment, edit,
//! delete (asked first), events, the keys and the palette, closing, and checking a request out.

use crate::hosting_common;

use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::item::{Compose, ItemEvent, ItemView, Phase};
use gitpoulpi_hosting::conversation::{Actor, ActorKind, Event, EventKind, TimelineEntry};
use gitpoulpi_link::hosting_rows::{HostingList, HostingRow, PrGroup};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Focusable as _, TestAppContext};
use hosting_common::*;

type Fixture = (
    AnyWindowHandle,
    Entity<Workspace>,
    gitpoulpi_testkit::FixtureRepo,
);

/// Opens the conversation of issue #10 with Enter on its row and waits for it to load.
fn open_issue(cx: &mut TestAppContext, host: &Host) -> Fixture {
    let repo = repo();
    let (window, ws) = open(cx, &repo, host, true);
    focus_sections(cx, window, &ws);
    select_item(cx, &ws, "#10");
    key(cx, window, "enter");
    wait_until(cx, "the conversation", |cx| ready(cx, &ws));
    (window, ws, repo)
}

fn ready(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    ws.read_with(cx, |ws, cx| {
        ws.item().is_some_and(|v| {
            let v = v.read(cx);
            *v.phase() == Phase::Ready && v.identity().is_some()
        })
    })
}

fn item(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Entity<ItemView> {
    ws.read_with(cx, |ws, _| ws.item().cloned())
        .expect("a conversation is open")
}

fn entries(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    let v = item(cx, ws);
    v.read_with(cx, |v, _| v.shown().len())
}

fn composer(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> String {
    let v = item(cx, ws);
    v.read_with(cx, |v, cx| v.composer_text(cx))
}

fn type_composer(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    text: &str,
) {
    let v = item(cx, ws);
    cx.update_window(window, |_, w, cx| {
        v.update(cx, |v, cx| v.set_composer_text(text, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
}

fn send(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) {
    let v = item(cx, ws);
    cx.update_window(window, |_, w, cx| v.update(cx, |v, cx| v.send(w, cx)))
        .unwrap();
    cx.run_until_parked();
}

fn focus_item(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) {
    let v = item(cx, ws);
    cx.update_window(window, |_, w, cx| {
        let h = v.read(cx).focus_handle(cx);
        h.focus(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn answer_question(cx: &mut TestAppContext, window: AnyWindowHandle, ix: usize) {
    let done = cx
        .update_window(window, |_, w, cx| {
            gitpoulpi_desktop::dialogs::answer_open(ix, w, cx)
        })
        .unwrap();
    assert!(done, "a question is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn enter_on_an_issue_opens_its_conversation_in_place_of_the_log(cx: &mut TestAppContext) {
    let host = Host::new();
    let (_window, ws, _repo) = open_issue(cx, &host);
    assert!(ws.read_with(cx, |ws, _| ws.item_is_open()));
    let v = item(cx, &ws);
    v.read_with(cx, |v, _| {
        let page = v.page().unwrap();
        assert_eq!(page.header.title, "The conversation");
        assert_eq!(page.header.body.text, "The description of the item");
        assert_eq!(v.target().reference, "#10");
        assert!(v.has_older());
        assert_eq!(v.identity().unwrap().login.as_deref(), Some("kai"));
    });
    assert_eq!(entries(cx, &ws), 2);
    assert_eq!(host.saw("timeline 10 newest"), 1);
}

#[gpui_kit::test]
fn load_older_adds_the_entries_before_and_keeps_the_selection(cx: &mut TestAppContext) {
    let host = Host::new();
    let (window, ws, _repo) = open_issue(cx, &host);
    focus_item(cx, window, &ws);
    let v = item(cx, &ws);
    v.update(cx, |v, cx| v.select(1, cx));
    key(cx, window, "m");
    wait_until(cx, "the older entries", |cx| entries(cx, &ws) == 3);
    v.read_with(cx, |v, _| {
        assert!(!v.has_older());
        assert_eq!(
            v.selected_index(),
            Some(2),
            "the selected entry is still the selected one"
        );
        assert_eq!(v.selected_comment().unwrap().id, "c4");
    });
    assert_eq!(host.saw("timeline 10 older"), 1);
}

#[gpui_kit::test]
fn a_reply_goes_to_the_discussion_and_a_flat_comment_is_answered_with_a_mention(
    cx: &mut TestAppContext,
) {
    let host = Host::new();
    let (window, ws, _repo) = open_issue(cx, &host);
    focus_item(cx, window, &ws);
    let v = item(cx, &ws);
    v.update(cx, |v, cx| v.select(0, cx));
    key(cx, window, "r");
    assert!(matches!(
        v.read_with(cx, |v, _| v.composing().cloned()),
        Some(Compose::Reply { .. })
    ));
    type_composer(cx, window, &ws, "I agree");
    send(cx, window, &ws);
    wait_until(cx, "the reply", |_| host.saw("reply 10 d1") == 1);
    assert_eq!(
        host.calls()
            .iter()
            .find(|c| c.starts_with("reply"))
            .unwrap(),
        "reply 10 d1 \"I agree\""
    );
    // The view reads the conversation again after a post, and the composer closes.
    wait_until(cx, "the refresh", |_| host.saw("timeline 10 newest") == 2);
    assert!(v.read_with(cx, |v, _| v.composing() == Some(&Compose::New)));

    // A comment with no discussion is answered with a new comment that mentions its author.
    v.update(cx, |v, cx| v.select(1, cx));
    focus_item(cx, window, &ws);
    key(cx, window, "r");
    type_composer(cx, window, &ws, "thanks");
    send(cx, window, &ws);
    wait_until(cx, "the post", |_| host.saw("post 10") == 1);
    assert_eq!(
        host.calls().iter().find(|c| c.starts_with("post")).unwrap(),
        "post 10 \"@lee thanks\" internal=false"
    );
}

#[gpui_kit::test]
fn quote_prefills_the_composer_and_an_empty_text_is_not_sent(cx: &mut TestAppContext) {
    let host = Host::new();
    let (window, ws, _repo) = open_issue(cx, &host);
    focus_item(cx, window, &ws);
    let v = item(cx, &ws);
    v.update(cx, |v, cx| v.select(0, cx));
    key(cx, window, "shift-q");
    assert_eq!(composer(cx, &ws), "> Newest comment\n> second line\n\n");
    // Clear it and the send is refused with the reason.
    type_composer(cx, window, &ws, "");
    send(cx, window, &ws);
    assert!(
        notice(cx, &ws).contains("write something"),
        "{}",
        notice(cx, &ws)
    );
    assert_eq!(host.saw("post"), 0);
    // `c` starts a new comment.
    focus_item(cx, window, &ws);
    key(cx, window, "c");
    type_composer(cx, window, &ws, "A brand new comment");
    send(cx, window, &ws);
    wait_until(cx, "the post", |_| host.saw("post 10") == 1);
}

#[gpui_kit::test]
fn only_your_own_comment_is_edited_and_deleting_asks_first(cx: &mut TestAppContext) {
    let host = Host::new();
    let (window, ws, _repo) = open_issue(cx, &host);
    focus_item(cx, window, &ws);
    let v = item(cx, &ws);
    // Somebody else's comment: refused with the reason.
    v.update(cx, |v, cx| v.select(1, cx));
    key(cx, window, "e");
    assert!(notice(cx, &ws).contains("your own"), "{}", notice(cx, &ws));
    assert!(v.read_with(cx, |v, _| v.composing() == Some(&Compose::New)));
    key(cx, window, "d");
    assert!(
        !dialog_open(cx, window),
        "no question for a comment that is not yours"
    );

    // Yours: the composer holds its text.
    v.update(cx, |v, cx| v.select(0, cx));
    key(cx, window, "e");
    assert_eq!(composer(cx, &ws), "Newest comment\nsecond line");
    type_composer(cx, window, &ws, "Edited text");
    send(cx, window, &ws);
    wait_until(cx, "the edit", |_| host.saw("edit 10 c3") == 1);
    assert_eq!(
        host.calls().iter().find(|c| c.starts_with("edit")).unwrap(),
        "edit 10 c3 \"Edited text\""
    );

    // Delete asks the terminal UI's question: [Keep] [Delete], the focus on Keep, so Enter keeps it.
    use gitpoulpi_i18n::msg::item_view as m;
    focus_item(cx, window, &ws);
    key(cx, window, "d");
    assert!(dialog_open(cx, window));
    let (title, lines, labels, focused) = cx.update(|cx| {
        let d = gitpoulpi_desktop::dialogs::current(cx).expect("the question");
        let d = d.read(cx);
        let spec = d.spec();
        (
            spec.title.clone(),
            spec.lines.clone(),
            spec.choices
                .iter()
                .map(|c| c.label.clone())
                .collect::<Vec<_>>(),
            d.highlighted(),
        )
    });
    assert_eq!(title, m::DELETE_TITLE.get());
    assert_eq!(lines, vec![m::DELETE_BODY.get().to_string()]);
    assert_eq!(labels, vec![m::DELETE_KEEP.get(), m::DELETE_CONFIRM.get()]);
    assert_eq!(focused, Some(0), "Keep is the default");
    key(cx, window, "enter");
    assert!(!dialog_open(cx, window));
    assert_eq!(host.saw("delete"), 0, "Enter kept the comment");
    // Right moves to Delete, Enter presses it.
    key(cx, window, "d");
    key(cx, window, "right");
    key(cx, window, "enter");
    wait_until(cx, "the delete", |_| host.saw("delete 10 c3") == 1);
}

#[gpui_kit::test]
fn events_can_be_hidden_and_the_page_and_links_are_one_key_away(cx: &mut TestAppContext) {
    let mut host = Host::new();
    host.newest.insert(
        0,
        TimelineEntry::Event(Event {
            id: "e1".into(),
            actor: Some(Actor::new("kai", "kai", ActorKind::User)),
            at: "2026-09-29T09:00:00Z".into(),
            kind: EventKind::Closed,
        }),
    );
    let (window, ws, _repo) = open_issue(cx, &host);
    focus_item(cx, window, &ws);
    assert_eq!(entries(cx, &ws), 3);
    key(cx, window, "v");
    assert_eq!(entries(cx, &ws), 2, "`v` hides the events");
    key(cx, window, "v");
    assert_eq!(entries(cx, &ws), 3);
    key(cx, window, "o");
    assert!(notice(cx, &ws).contains("issues/10"), "{}", notice(cx, &ws));
    let v = item(cx, &ws);
    v.update(cx, |v, cx| v.select(1, cx));
    key(cx, window, "y");
    let copied = cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(
        copied.as_deref(),
        Some("https://gitlab.example.com/g/p/-/notes/c3")
    );
}

/// Esc in the comment box goes back to the list and keeps the text, as the terminal UI's `composer_key`;
/// the next Esc is the list's and asks before the typed text is lost. Real gestures: `c`, typed keys, Esc, Esc.
///
/// Falsified: without the composer's Esc handler the first Esc leaves the keyboard in the box; with
/// `request_close` closing at once the second Esc throws the text away without asking.
#[gpui_kit::test]
fn escape_in_the_comment_box_goes_back_to_the_list_then_asks(cx: &mut TestAppContext) {
    let host = Host::new();
    let (window, ws, _repo) = open_issue(cx, &host);
    focus_item(cx, window, &ws);
    key(cx, window, "c");
    let in_box = |cx: &mut TestAppContext| {
        let v = item(cx, &ws);
        cx.update_window(window, |_, w, cx| v.read(cx).composer_focused(w, cx))
            .unwrap()
    };
    assert!(in_box(cx), "c puts the keyboard in the comment box");
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_input("draft");
    v.run_until_parked();
    key(cx, window, "escape");
    assert!(!in_box(cx), "Esc leaves the box");
    assert!(ws.read_with(cx, |ws, _| ws.item().is_some()), "still open");
    assert_eq!(composer(cx, &ws), "draft", "the text is kept");
    // The next Esc is the list's: with text typed it asks first, as the terminal UI's guard.
    key(cx, window, "escape");
    assert!(
        cx.update(|cx| gitpoulpi_desktop::dialogs::current(cx))
            .is_some(),
        "a typed comment is not thrown away silently"
    );
    assert!(ws.read_with(cx, |ws, _| ws.item().is_some()));
    // Discard throws the text away and closes the view.
    answer_question(cx, window, 1);
    assert!(
        ws.read_with(cx, |ws, _| ws.item().is_none()),
        "Discard closes"
    );
}

#[gpui_kit::test]
fn escape_and_the_palette_close_the_view_and_its_rows_follow_it(cx: &mut TestAppContext) {
    let host = Host::new();
    let (window, ws, _repo) = open_issue(cx, &host);
    focus_item(cx, window, &ws);
    key(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.item().is_none() && !ws.item_is_open()));
    // Opened again, the palette command closes it too, and its rows are dimmed when none is open.
    focus_sections(cx, window, &ws);
    key(cx, window, "enter");
    wait_until(cx, "the conversation", |cx| ready(cx, &ws));
    let ctx = cx
        .update_window(window, |_, w, cx| {
            gitpoulpi_desktop::commands::context::window_state(w, cx).palette_context()
        })
        .unwrap();
    assert!(ctx.item.is_some_and(|i| i.loaded && i.has_older));
    run(cx, window, "palette.item_close");
    assert!(ws.read_with(cx, |ws, _| ws.item().is_none()));
    let ctx = cx
        .update_window(window, |_, w, cx| {
            gitpoulpi_desktop::commands::context::window_state(w, cx).palette_context()
        })
        .unwrap();
    assert!(ctx.item.is_none());
    let rows = gitpoulpi_desktop::commands::palette::rows("Conversation: Load Older", ctx);
    assert!(
        rows[0].dim && rows[0].reason.is_some(),
        "no conversation is open"
    );
    // Running it anyway answers in the status line.
    run(cx, window, "palette.item_load_older");
    assert!(
        notice(cx, &ws).contains("no conversation"),
        "{}",
        notice(cx, &ws)
    );
}

#[gpui_kit::test]
fn a_host_with_no_conversation_says_so_and_the_view_still_closes(cx: &mut TestAppContext) {
    let mut host = Host::new();
    host.readable = false;
    let repo = repo();
    let (window, ws) = open(cx, &repo, &host, true);
    focus_sections(cx, window, &ws);
    select_item(cx, &ws, "#10");
    key(cx, window, "enter");
    wait_until(cx, "the failure", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.item()
                .is_some_and(|v| matches!(v.read(cx).phase(), Phase::Failed(_)))
        })
    });
    run(cx, window, "palette.item_close");
    assert!(ws.read_with(cx, |ws, _| ws.item().is_none()));
}

/// The terminal UI's row menu of a request on a provider with a review (`hosting_ui/actions.rs`): Review...
/// first, then the browser rows, and no Open conversation row.
#[gpui_kit::test]
fn a_requests_menu_leads_with_the_review_and_has_no_conversation_row(cx: &mut TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open(cx, &repo, &host, true);
    let h = hosting(cx, &ws);
    h.update(cx, |h, cx| {
        h.select(HostingList::Pulls, HostingRow::Group(PrGroup::All), cx)
    });
    cx.update_window(window, |_, w, cx| h.update(cx, |h, cx| h.activate(w, cx)))
        .unwrap();
    cx.run_until_parked();
    select_item(cx, &ws, "Add the topic");
    focus_sections(cx, window, &ws);
    key(cx, window, "shift-f10");
    let labels = menu_labels(cx, &ws);
    assert_eq!(
        labels.first().map(String::as_str),
        Some(gitpoulpi_i18n::msg::hosting_ui::REVIEW.get()),
        "{labels:?}"
    );
    assert!(
        !labels
            .iter()
            .any(|l| l == gitpoulpi_i18n::msg::item_view::OPEN_CONVERSATION.get()),
        "{labels:?}"
    );
}

#[gpui_kit::test]
fn a_requests_conversation_checks_its_branch_out(cx: &mut TestAppContext) {
    let host = Host::new();
    let repo = repo();
    repo.git(&["checkout", "main"]);
    let (window, ws) = open(cx, &repo, &host, true);
    let h = hosting(cx, &ws);
    h.update(cx, |h, cx| {
        h.select(HostingList::Pulls, HostingRow::Group(PrGroup::All), cx)
    });
    cx.update_window(window, |_, w, cx| h.update(cx, |h, cx| h.activate(w, cx)))
        .unwrap();
    cx.run_until_parked();
    select_item(cx, &ws, "Add the topic");
    focus_sections(cx, window, &ws);
    // Enter and the row menu open the review of a request where one exists (the terminal UI's menu has
    // no conversation row then); the conversation is still the hosting panel's act.
    h.update(cx, |h, cx| {
        h.run(
            gitpoulpi_desktop::hosting::HostingAct::Conversation {
                number: 1,
                pr: true,
            },
            cx,
        )
    });
    wait_until(cx, "the conversation", |cx| ready(cx, &ws));
    let v = item(cx, &ws);
    v.read_with(cx, |v, _| {
        let pr = v.request().expect("the request's own row");
        assert_eq!(
            (pr.source_branch.as_str(), pr.target_branch.as_str()),
            ("topic", "main")
        );
    });
    // The Check out button of the bar: the same effect as the menu row.
    v.update(cx, |_, cx| cx.emit(ItemEvent::Checkout(1)));
    wait_until(cx, "the branch checked out", |_| head(&repo) == "topic");
}

#[gpui_kit::test]
fn a_view_and_a_conversation_never_hide_each_other(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::app::View;
    let host = Host::new();
    let (window, ws, _repo) = open_issue(cx, &host);
    // The editor opens over the conversation and closing it brings the conversation back.
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| {
            ws.open_view(View::Editor("a.txt".into()), w, cx)
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, _| ws.view_open() && !ws.item_is_open()));
    // A conversation is refused while the view is open (its unsaved work is never hidden).
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| {
            let target = ws.item().unwrap().read(cx).target().clone();
            ws.open_item(target, w, cx)
        })
    })
    .unwrap();
    assert!(ws.read_with(cx, |ws, _| ws.view_open()));
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| ws.close_view(w, cx))
    })
    .unwrap();
    assert!(ws.read_with(cx, |ws, _| ws.item_is_open() && !ws.view_open()));
}

#[gpui_kit::test]
fn the_head_and_the_footer_are_laid_out_like_the_terminals_and_their_buttons_work(
    cx: &mut TestAppContext,
) {
    use crate::gesture_common as g;
    let host = Host::new();
    let (window, ws, _repo) = open_issue(cx, &host);
    // Top to bottom: the title line, the info line, the bar, the "Posting as" row ... the key hints.
    let y = |cx: &mut TestAppContext, sel: &str| f32::from(g::bounds(cx, window, sel).origin.y);
    let (title, info, back, identity, footer) = (
        y(cx, "item-title"),
        y(cx, "item-info"),
        y(cx, "item-back"),
        y(cx, "item-identity"),
        y(cx, "item-footer"),
    );
    assert!(title < info && info < back && back < identity && identity < footer);
    // The bar: Back, Refresh, Browser, left to right on one line.
    let x = |cx: &mut TestAppContext, sel: &str| f32::from(g::bounds(cx, window, sel).origin.x);
    let (b, r, o) = (
        x(cx, "item-back"),
        x(cx, "item-refresh"),
        x(cx, "item-browser"),
    );
    assert!(b < r && r < o);
    assert_eq!(y(cx, "item-refresh"), back);
    // Back is grayed while no link was followed: a click does nothing and the view stays.
    let at = g::centre(cx, window, "item-back");
    g::click_at(cx, window, at, Default::default());
    assert!(ws.read_with(cx, |ws, _| ws.item_is_open()));
    // Refresh asks the host again.
    let before = host.saw("timeline 10 newest");
    let at = g::centre(cx, window, "item-refresh");
    g::click_at(cx, window, at, Default::default());
    wait_until(cx, "the refresh", |_| {
        host.saw("timeline 10 newest") > before
    });
    // The close cross closes the view.
    let at = g::centre(cx, window, "item-close");
    g::click_at(cx, window, at, Default::default());
    assert!(!ws.read_with(cx, |ws, _| ws.item_is_open()));
}

/// "Load older" sits above the opening post, as wide as its words, and counts what is not loaded yet
/// (the host's total less the entries held), as the terminal UI's button; a click on it loads them.
#[gpui_kit::test]
fn load_older_sits_above_the_opening_and_counts_what_is_left(cx: &mut TestAppContext) {
    use crate::gesture_common as g;
    let host = Host::new();
    let (window, ws, _repo) = open_issue(cx, &host);
    let v = item(cx, &ws);
    assert_eq!(
        v.read_with(cx, |v, _| v.older_count()),
        Some(1),
        "three in all, two held"
    );
    g::settle(cx, window);
    let older = g::bounds(cx, window, "item-older");
    let opening = g::bounds(cx, window, "item-opening");
    assert!(
        older.bottom() <= opening.origin.y,
        "above the opening: {older:?} {opening:?}"
    );
    assert!(
        older.size.width < opening.size.width / 2.0,
        "as wide as its words: {older:?}"
    );
    let at = g::centre(cx, window, "item-older");
    g::click_at(cx, window, at, Default::default());
    wait_until(cx, "the older entries", |cx| entries(cx, &ws) == 3);
    assert_eq!(v.read_with(cx, |v, _| v.older_count()), None);
}
