//! Headless tests of the rest of the conversation view and of the issue references, on the real main
//! window against a fake host (no socket, no real config, no token): the unread markers and "Next unread
//! entry", the links and diagrams of an entry, "Open code of thread", the comment box's Write / Preview /
//! Split, the metadata button, a multi-line description in the create forms, and the references of a commit
//! message and the chooser that types one into the commit message.

use crate::hosting_common;

use gitpoulpi_core::domain::Oid;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::item::{ComposerMode, ItemView, Phase};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, ClipboardItem, Entity, Focusable as _, TestAppContext,
};
use hosting_common::refs::answer;
use hosting_common::*;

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

fn seen_key() -> String {
    gitpoulpi_session::conversation_key("corp", "g/p", "issue", 10)
}

fn saved_seen(repo: &gitpoulpi_testkit::FixtureRepo) -> Option<String> {
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    gitpoulpi_session::RepoState::load(&path)
        .ok()?
        .conversation_seen
        .get(&seen_key())
        .map(|s| s.at.clone())
}

fn open_issue(
    cx: &mut TestAppContext,
    host: &Host,
    seen: Option<&str>,
) -> (
    AnyWindowHandle,
    Entity<Workspace>,
    gitpoulpi_testkit::FixtureRepo,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo, host, true);
    // What the last visit left, written once the window has linked the sections (that writes the file too).
    if let Some(at) = seen {
        let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
        let mut state = gitpoulpi_session::RepoState::load(&path).unwrap_or_default();
        state.mark_conversation_seen(&seen_key(), at, "c0", 1);
        state.save(&path).unwrap();
    }
    focus_sections(cx, window, &ws);
    select_item(cx, &ws, "#10");
    key(cx, window, "enter");
    wait_until(cx, "the conversation", |cx| ready(cx, &ws));
    (window, ws, repo)
}

/// A host whose second comment (by somebody else) holds an address and a Mermaid diagram.
fn linked_host() -> Host {
    let mut host = Host::new();
    host.newest[1] = TimelineEntryExt::comment(
        "c4",
        "lee",
        "See https://example.com/doc for it.\n\n```mermaid\ngraph TD\nA-->B\n```\n",
    );
    host
}

struct TimelineEntryExt;
impl TimelineEntryExt {
    fn comment(id: &str, who: &str, text: &str) -> gitpoulpi_hosting::conversation::TimelineEntry {
        gitpoulpi_hosting::conversation::TimelineEntry::Comment(comment(id, who, text, None))
    }
}

// -- unread ----------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn entries_after_the_last_visit_by_others_are_unread_and_n_jumps_to_them(cx: &mut TestAppContext) {
    let host = Host::new();
    let (window, ws, repo) = open_issue(cx, &host, Some("2026-09-29T09:00:00Z"));
    let v = item(cx, &ws);
    // The comment of somebody else is new; the viewer's own never is.
    assert_eq!(
        (0..2)
            .map(|i| v.read_with(cx, |v, _| v.is_unread_at(i)))
            .collect::<Vec<_>>(),
        vec![false, true]
    );
    assert!(v.read_with(cx, |v, _| v.has_unread()));
    // Drawn as the terminal UI's: the accent bar down the entry's left edge and "new" after its head
    // (falsified: with the old dot before the author, neither is drawn).
    {
        use crate::gesture_common::{drawn, settle};
        settle(cx, window);
        assert!(drawn(cx, window, "item-unread-bar-1"), "the unread bar");
        assert!(
            drawn(cx, window, "item-entry-author-100-new"),
            "the new tag"
        );
        assert!(
            !drawn(cx, window, "item-unread-bar-0"),
            "the read entry has none"
        );
        assert!(!drawn(cx, window, "item-entry-author-0-new"));
    }
    // From the first entry, "next" goes to the one unread entry.
    v.update(cx, |v, cx| v.select(0, cx));
    key(cx, window, "n");
    assert_eq!(v.read_with(cx, |v, _| v.selected_index()), Some(1));
    // With one unread entry and it selected, there is no other one: the palette row says why.
    run(cx, window, "palette.item_next_unread");
    assert!(
        notice(cx, &ws).contains("nothing new"),
        "{}",
        notice(cx, &ws)
    );
    // Leaving leaves the newest entry as seen: the next visit has nothing unread.
    assert_eq!(saved_seen(&repo), Some("2026-09-29T09:00:00Z".to_string()));
    key(cx, window, "escape");
    assert_eq!(saved_seen(&repo), Some("2026-09-29T10:00:00Z".to_string()));
    focus_sections(cx, window, &ws);
    key(cx, window, "enter");
    wait_until(cx, "the conversation", |cx| ready(cx, &ws));
    let v = item(cx, &ws);
    assert!(!v.read_with(cx, |v, _| v.has_unread()));
}

#[gpui_kit::test]
fn a_first_visit_has_nothing_unread(cx: &mut TestAppContext) {
    let host = Host::new();
    let (window, ws, _repo) = open_issue(cx, &host, None);
    let v = item(cx, &ws);
    assert!(!v.read_with(cx, |v, _| v.has_unread()));
    run(cx, window, "palette.item_next_unread");
    assert!(
        notice(cx, &ws).contains("nothing new"),
        "{}",
        notice(cx, &ws)
    );
}

// -- links, diagrams and code ------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_links_of_an_entry_are_listed_and_an_address_is_shown_before_it_opens(
    cx: &mut TestAppContext,
) {
    let host = linked_host();
    let (window, ws, _repo) = open_issue(cx, &host, None);
    let v = item(cx, &ws);
    v.update(cx, |v, cx| v.select(1, cx));
    let links = v.read_with(cx, |v, _| v.selected_links());
    assert_eq!(links.len(), 2, "{links:?}");
    run(cx, window, "palette.item_links");
    let rows = chooser_labels(cx);
    assert_eq!(rows[0], "https://example.com/doc");
    assert!(rows[1].starts_with("Diagram:"), "{rows:?}");
    choose(cx, window, "https://example.com/doc");
    // The address is shown first; Cancel opens nothing.
    let lines = cx
        .update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .expect("a question")
        .read_with(cx, |q, _| q.spec().lines.clone());
    assert!(
        lines.contains(&"https://example.com/doc".to_string()),
        "{lines:?}"
    );
    answer(cx, window, 1);
    assert!(!dialog_open(cx, window));
    // An entry with no links says so.
    v.update(cx, |v, cx| v.select(0, cx));
    run(cx, window, "palette.item_links");
    assert!(notice(cx, &ws).contains("no links"), "{}", notice(cx, &ws));
}

/// A link to a commit of this repository does what the terminal's does (`ItemEffect::ShowCommit`): the
/// conversation closes and the Log shows the commit selected, nothing opens in a browser.
#[gpui_kit::test]
fn a_commit_link_reveals_the_commit_in_the_log_instead_of_opening_its_address(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let sha = repo.git(&["rev-parse", "HEAD"]).trim().to_string();
    let mut host = Host::new();
    host.newest[1] = TimelineEntryExt::comment("c4", "lee", &format!("fixed in g/p@{sha}"));
    let (window, ws) = open(cx, &repo, &host, true);
    focus_sections(cx, window, &ws);
    select_item(cx, &ws, "#10");
    key(cx, window, "enter");
    wait_until(cx, "the conversation", |cx| ready(cx, &ws));
    let v = item(cx, &ws);
    v.update(cx, |v, cx| v.select(1, cx));
    run(cx, window, "palette.item_links");
    let rows = chooser_labels(cx);
    let want = rows
        .iter()
        .find(|l| l.contains(&sha[..10]))
        .cloned()
        .unwrap_or_else(|| panic!("a commit row in {rows:?}"));
    choose(cx, window, &want);
    wait_until(cx, "the conversation closed", |cx| {
        ws.read_with(cx, |ws, _| ws.item().is_none())
    });
    let head = gitpoulpi_core::domain::Oid::from_hex(&sha).unwrap();
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit()),
        Some(head),
        "the Log has the commit selected"
    );
    assert!(cx.opened_url().is_none(), "no address was opened");
    assert!(!dialog_open(cx, window), "no question asked");
}

#[gpui_kit::test]
fn a_diagram_opens_in_the_viewer_and_its_script_can_be_copied(cx: &mut TestAppContext) {
    let host = linked_host();
    let (window, ws, _repo) = open_issue(cx, &host, None);
    let v = item(cx, &ws);
    v.update(cx, |v, cx| v.select(1, cx));
    // Its only diagram opens at once; the key is `g`.
    focus_item(cx, window, &ws);
    key(cx, window, "g");
    let lines = cx
        .update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .expect("the viewer")
        .read_with(cx, |q, _| q.spec().lines.clone());
    assert_eq!(lines, vec!["graph TD".to_string(), "A-->B".to_string()]);
    answer(cx, window, 0);
    let copied: Option<ClipboardItem> = cx.read_from_clipboard();
    assert_eq!(
        copied.and_then(|c| c.text()),
        Some("graph TD\nA-->B".to_string())
    );
    // An entry with no diagram says so.
    v.update(cx, |v, cx| v.select(0, cx));
    run(cx, window, "palette.item_open_diagram");
    assert!(
        notice(cx, &ws).contains("no diagram"),
        "{}",
        notice(cx, &ws)
    );
}

#[gpui_kit::test]
fn the_code_of_a_thread_needs_the_review_and_the_conversation_says_so(cx: &mut TestAppContext) {
    let host = Host::new();
    let (window, ws, _repo) = open_issue(cx, &host, None);
    run(cx, window, "palette.item_open_code");
    assert!(notice(cx, &ws).contains("review"), "{}", notice(cx, &ws));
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

// -- the comment box --------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn preview_and_split_show_the_text_as_the_host_will_and_the_keys_toggle_them(
    cx: &mut TestAppContext,
) {
    let host = Host::new();
    let (window, ws, _repo) = open_issue(cx, &host, None);
    let v = item(cx, &ws);
    assert_eq!(v.read_with(cx, |v, _| v.mode()), ComposerMode::Write);
    run(cx, window, "palette.item_toggle_preview");
    assert_eq!(v.read_with(cx, |v, _| v.mode()), ComposerMode::Preview);
    run(cx, window, "palette.item_toggle_preview");
    assert_eq!(v.read_with(cx, |v, _| v.mode()), ComposerMode::Write);
    run(cx, window, "palette.item_toggle_split");
    assert_eq!(v.read_with(cx, |v, _| v.mode()), ComposerMode::Split);
    // The keys of the Markdown editor, with the comment box focused: Alt+P, Alt+L.
    cx.update_window(window, |_, w, cx| v.update(cx, |v, cx| v.start_new(w, cx)))
        .unwrap();
    cx.run_until_parked();
    key(cx, window, "alt-p");
    assert_eq!(v.read_with(cx, |v, _| v.mode()), ComposerMode::Preview);
    key(cx, window, "alt-l");
    assert_eq!(v.read_with(cx, |v, _| v.mode()), ComposerMode::Split);
    key(cx, window, "alt-l");
    assert_eq!(v.read_with(cx, |v, _| v.mode()), ComposerMode::Write);
}

/// Each of the Markdown editor's send keys (`md_editor.submit`: Ctrl+Enter, Ctrl+S, Alt+Enter) posts the
/// comment, as in the terminal UI.
#[gpui_kit::test]
fn the_comment_box_sends_with_ctrl_s(cx: &mut TestAppContext) {
    sends_with(cx, "ctrl-s");
}

#[gpui_kit::test]
fn the_comment_box_sends_with_alt_enter(cx: &mut TestAppContext) {
    sends_with(cx, "alt-enter");
}

fn sends_with(cx: &mut TestAppContext, chord: &'static str) {
    {
        let host = Host::new();
        let (window, ws, _repo) = open_issue(cx, &host, None);
        let v = item(cx, &ws);
        cx.update_window(window, |_, w, cx| {
            v.update(cx, |v, cx| {
                v.start_new(w, cx);
                v.set_composer_text("A reply", w, cx);
            })
        })
        .unwrap();
        cx.run_until_parked();
        key(cx, window, chord);
        wait_until(cx, chord, |_| host.saw("post 10") == 1);
    }
}

#[gpui_kit::test]
fn the_comment_box_sends_with_the_markdown_editors_key(cx: &mut TestAppContext) {
    let host = Host::new();
    let (window, ws, _repo) = open_issue(cx, &host, None);
    let v = item(cx, &ws);
    cx.update_window(window, |_, w, cx| {
        v.update(cx, |v, cx| {
            v.start_new(w, cx);
            v.set_composer_text("A reply\nwith two lines", w, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    key(cx, window, "ctrl-enter");
    wait_until(cx, "the post", |_| host.saw("post 10") == 1);
    assert!(
        host.calls()
            .iter()
            .any(|c| c.contains("A reply\\nwith two lines")),
        "{:?}",
        host.calls()
    );
}

/// Cancel under the comment box (the terminal's `cancel_composer`): typed text asks "Discard changes?"
/// with Keep editing as the default, Discard puts the box away and the timeline has the keyboard.
#[gpui_kit::test]
fn cancel_on_a_typed_comment_asks_first_and_discarding_gives_the_timeline_the_keyboard(
    cx: &mut TestAppContext,
) {
    let host = Host::new();
    let (window, ws, _repo) = open_issue(cx, &host, None);
    let v = item(cx, &ws);
    cx.update_window(window, |_, w, cx| {
        v.update(cx, |v, cx| {
            v.start_new(w, cx);
            v.set_composer_text("half a thought", w, cx);
            v.cancel_compose(w, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    assert!(dialog_open(cx, window), "asks first");
    answer(cx, window, 0);
    assert_eq!(
        v.read_with(cx, |v, cx| v.composer_text(cx)),
        "half a thought",
        "Keep editing leaves the text"
    );
    cx.update_window(window, |_, w, cx| {
        v.update(cx, |v, cx| v.cancel_compose(w, cx))
    })
    .unwrap();
    assert!(dialog_open(cx, window));
    answer(cx, window, 1);
    assert_eq!(v.read_with(cx, |v, cx| v.composer_text(cx)), "");
    let focused = cx
        .update_window(window, |_, w, cx| v.read(cx).focus_handle(cx).is_focused(w))
        .unwrap();
    assert!(focused, "the timeline has the keyboard");
}

// -- the metadata from the conversation ------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_conversation_edits_the_metadata_of_its_item(cx: &mut TestAppContext) {
    let host = Host::new();
    let (window, ws, _repo) = open_issue(cx, &host, None);
    let v = item(cx, &ws);
    assert_eq!(
        v.read_with(cx, |v, _| v.meta_fields().len()),
        3,
        "an issue has no reviewers"
    );
    cx.update_window(window, |_, w, cx| v.update(cx, |v, cx| v.meta_menu(w, cx)))
        .unwrap();
    assert_eq!(chooser_labels(cx).len(), 3);
    choose(cx, window, "Edit labels");
    let p = cx
        .update(|cx| gitpoulpi_desktop::meta::view::current(cx))
        .expect("the picker");
    wait_until(cx, "the labels", |cx| {
        p.read_with(cx, |p, _| !p.labels().is_empty())
    });
    p.update(cx, |p, cx| p.toggle(1, cx));
    cx.update_window(window, |_, w, cx| p.update(cx, |p, cx| p.apply(w, cx)))
        .unwrap();
    wait_until(cx, "the edit", |_| host.saw("update_issue g/p 10") == 1);
    // The conversation is read again once the host took the edit.
    wait_until(cx, "the conversation read again", |_| {
        host.saw("timeline 10 newest") >= 2
    });
}

// -- the create forms -------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_descriptions_of_the_create_forms_take_several_lines(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_pull_request");
    // The title and the description follow the four repository and branch lists.
    type_into(cx, window, 4, "Ship the topic");
    type_into(cx, window, 5, "What it does:\n- one\n- two");
    type_into(cx, window, 3, "main");
    submit(cx, window);
    wait_until(cx, "the request", |_| host.saw("create_pr") == 1);
    assert!(
        host.calls()
            .iter()
            .any(|c| c.starts_with("create_pr") && c.contains("topic->main")),
        "{:?}",
        host.calls()
    );
    run(cx, window, "palette.hosting_create_issue");
    // Enter in the title submits; in the description it is a line break, so the text stays whole.
    type_into(cx, window, 0, "Broken");
    type_into(cx, window, 1, "Steps:\n1. open\n2. click");
    assert_eq!(
        form(cx).read_with(cx, |f, cx| f.values(cx).texts[1].clone()),
        "Steps:\n1. open\n2. click"
    );
    key(cx, window, "ctrl-s");
    wait_until(cx, "the issue", |_| host.saw("create_issue") == 1);
    assert!(
        host.calls()
            .iter()
            .any(|c| c.contains("Steps:\\n1. open\\n2. click")),
        "{:?}",
        host.calls()
    );
}

/// The pull request form's footer keys leave out, whole, a pair that does not fit beside the buttons (the
/// terminal UI's `dialog_kit::hints`): every key piece shown lies inside the key line, none is cut.
///
/// Falsified: with the pieces on one clipped line the last one ran past the line's right edge.
#[gpui_kit::test]
fn the_pull_request_forms_footer_keys_leave_out_a_pair_that_does_not_fit(cx: &mut TestAppContext) {
    use crate::gesture_common::{bounds, drawn};
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_create_pull_request");
    let line = bounds(cx, window, "form-keys");
    let pairs = form(cx).read_with(cx, |f, _| f.hint_line().matches(" \u{00b7} ").count() + 1);
    let mut shown = 0;
    for n in 0..pairs {
        let sel = format!("form-key-{n}");
        if !drawn(cx, window, &sel) {
            continue;
        }
        let piece = bounds(cx, window, &sel);
        if piece.top() >= line.bottom() {
            continue; // on the hidden second line: left out whole
        }
        shown += 1;
        assert!(
            piece.right() <= line.right() + gpui_kit::px(0.5),
            "pair {n} is cut: {piece:?} in {line:?}"
        );
    }
    assert!(shown >= 1, "the first keys are shown");
}

// -- issue references ---------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn an_issue_reference_is_typed_into_the_commit_message_as_a_word_of_its_own(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            let _ = r;
            cx.notify()
        })
    });
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| {
            ws.right
                .update(cx, |r, cx| r.set_message("Fix the login", "", w, cx))
        })
    })
    .unwrap();
    run(cx, window, "palette.hosting_insert_issue_ref");
    let rows = chooser_labels(cx);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows[0].starts_with("#10"), "{rows:?}");
    choose(cx, window, "#11");
    let summary = ws.read_with(cx, |ws, cx| ws.right.read(cx).summary_text(cx));
    assert!(summary.contains("#11"), "{summary}");
    assert!(notice(cx, &ws).contains("#11"), "{}", notice(cx, &ws));
    // The key of the commit message (Alt+R) does the same, at the end of what the summary holds.
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| {
            ws.right.update(cx, |r, cx| r.focus_summary(w, cx))
        })
    })
    .unwrap();
    cx.run_until_parked();
    key(cx, window, "alt-r");
    choose(cx, window, "#10");
    let summary = ws.read_with(cx, |ws, cx| ws.right.read(cx).summary_text(cx));
    assert!(
        summary.contains("#11") && summary.contains("#10"),
        "{summary}"
    );
}

#[gpui_kit::test]
fn the_references_of_the_selected_commit_open_on_the_host(cx: &mut TestAppContext) {
    let repo = repo();
    repo.git(&["commit", "--allow-empty", "-m", "Fix the thing, closes #10"]);
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    let tip = Oid::from_hex(repo.git(&["rev-parse", "HEAD"]).trim()).unwrap();
    wait_until(cx, "the commit in the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count() > 2)
    });
    ws.update(cx, |ws, cx| {
        ws.log.update(cx, |l, cx| l.select_oid(tip, cx))
    });
    cx.run_until_parked();
    // One reference opens at once.
    run(cx, window, "palette.hosting_open_commit_reference");
    assert!(notice(cx, &ws).contains("issues/10"), "{}", notice(cx, &ws));
    // A commit with none says why.
    let other = Oid::from_hex(repo.git(&["rev-parse", "main"]).trim()).unwrap();
    ws.update(cx, |ws, cx| {
        ws.log.update(cx, |l, cx| l.select_oid(other, cx))
    });
    cx.run_until_parked();
    run(cx, window, "palette.hosting_open_commit_reference");
    assert!(
        !notice(cx, &ws).contains("issues/10"),
        "{}",
        notice(cx, &ws)
    );
}

/// A click on a resolving `#10` in the commit message opens it in the browser and the status line says so
/// (the terminal UI's click on a reference, the same `input.opened_in_browser` text). Real clicks along the
/// summary until the link is hit.
#[gpui_kit::test]
fn a_click_on_a_reference_in_the_message_says_it_was_opened_in_the_browser(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    repo.git(&["commit", "--allow-empty", "-m", "Fix the thing, closes #10"]);
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    let tip = Oid::from_hex(repo.git(&["rev-parse", "HEAD"]).trim()).unwrap();
    wait_until(cx, "the commit in the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count() > 2)
    });
    ws.update(cx, |ws, cx| {
        ws.log.update(cx, |l, cx| l.select_oid(tip, cx))
    });
    cx.run_until_parked();
    crate::gesture_common::settle(cx, window);
    let summary = crate::gesture_common::bounds(cx, window, "detail-summary");
    let mut said = None;
    let mut x = summary.left() + gpui_kit::px(4.0);
    while x < summary.right() && said.is_none() {
        let at = gpui_kit::point(x, summary.center().y);
        crate::gesture_common::click_at(cx, window, at, Default::default());
        let text = notice(cx, &ws);
        if text.contains("issues/10") {
            said = Some(text);
        }
        x += gpui_kit::px(6.0);
    }
    let said = said.expect("a click on the reference was answered");
    assert!(
        said.starts_with("opened ") && said.ends_with(" in your browser"),
        "{said}"
    );
}
