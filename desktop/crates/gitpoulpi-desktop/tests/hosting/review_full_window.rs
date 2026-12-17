//! Headless tests of the review as the terminal UI's full-window view: it covers the tabs, the side panes,
//! the toolbar and the status line, opens on the Overview with the request's conversation embedded (the
//! issue's view: "Posting as", the timeline, the docked New comment editor), its header rows are the
//! terminal's (title row with the pages, the request's title and state, facts, chips, actions), and Finish
//! review is a centred box with a verdict dropdown that keeps the host's refusal in it.

use crate::gesture_common as g;
use crate::review_common;

use gitpoulpi_app::palette::vocab::review::Tab;
use gitpoulpi_hosting::ReviewEvent;
use gpui_kit::{AppContext as _, Focusable as _};
use review_common::*;

/// Opened from the request's row (Enter), the review takes the window: no tab bar, no Refs or Changes
/// pane, no toolbar; it is on the Overview, whose conversation has the keyboard. Falsified: with
/// `Workspace::full_window` back to the conversation alone, the panes and the toolbar are drawn.
#[gpui_kit::test]
fn the_review_takes_the_whole_window_and_opens_on_the_overview(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review_on_overview(cx, &host, &repo);
    g::settle(cx, window);
    let v = view(cx, &ws);
    assert_eq!(v.read_with(cx, |v, _| v.tab()), Tab::Overview);
    for gone in ["pane-refs", "pane-right", "toolbar", "tab-home"] {
        assert!(!g::drawn(cx, window, gone), "{gone} is under the review");
    }
    for shown in [
        "rv-title",
        "rv-heading",
        "rv-actions",
        "rv-conversation",
        "review-footer",
    ] {
        assert!(g::drawn(cx, window, shown), "{shown}");
    }
    // The conversation is the issue's view, embedded: its "Posting as" line, no title or footer of its own.
    let conv = v.read_with(cx, |v, _| v.conversation().clone());
    assert!(conv.read_with(cx, |c, _| c.is_embedded()));
    assert!(g::drawn(cx, window, "item-identity"));
    assert!(!g::drawn(cx, window, "item-title"));
    assert!(!g::drawn(cx, window, "item-footer"));
    // It has the keyboard: `c` starts its New comment, not a line comment of the review.
    let focused = cx
        .update_window(window, |_, w, cx| {
            conv.read(cx).focus_handle(cx).contains_focused(w, cx)
        })
        .unwrap();
    assert!(focused, "the conversation has the keyboard on the Overview");
    // Closing gives the window back.
    key(cx, window, "escape");
    g::settle(cx, window);
    assert!(!ws.read_with(cx, |ws, _| ws.review_is_open()));
    assert!(g::drawn(cx, window, "pane-refs"));
    assert!(g::drawn(cx, window, "toolbar"));
}

/// The header rows in the terminal's order: "Review #n" with the pages and the cross on the first row, the
/// request's title with its state chip, the facts, the chips, then the action buttons (Check out first,
/// Finish review last). Falsified: with the pages back beside Check out on the bar, `rv-tab-files` is on
/// the actions' row.
#[gpui_kit::test]
fn the_header_rows_are_the_terminals(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, _ws) = open_review_on_overview(cx, &host, &repo);
    g::settle(cx, window);
    let b = |cx: &mut gpui_kit::TestAppContext, sel: &str| g::bounds(cx, window, sel);
    let (title, tab, close) = (b(cx, "rv-title"), b(cx, "rv-tab-files"), b(cx, "rv-close"));
    assert!(
        tab.top() < title.bottom() && tab.bottom() > title.top(),
        "pages on the title row"
    );
    assert!(close.left() >= tab.right(), "the cross ends the row");
    let heading = b(cx, "rv-heading");
    let state = b(cx, "rv-state");
    assert!(heading.top() >= title.bottom() - gpui_kit::px(1.0));
    assert!(
        state.right() > heading.right() - gpui_kit::px(80.0),
        "the state chip is at the right end"
    );
    let facts = b(cx, "rv-facts");
    let chip = b(cx, "rv-meta-0");
    let actions = b(cx, "rv-actions");
    assert!(facts.top() >= heading.bottom() - gpui_kit::px(1.0));
    assert!(chip.top() >= facts.bottom() - gpui_kit::px(1.0));
    assert!(actions.top() >= chip.bottom() - gpui_kit::px(1.0));
    let (checkout, finish) = (b(cx, "rv-checkout"), b(cx, "rv-finish"));
    assert!(checkout.left() < finish.left());
    assert!(
        finish.top() >= actions.top() && finish.bottom() <= actions.bottom() + gpui_kit::px(1.0)
    );
}

/// Finish review (its button) opens a box centred over the review, not a strip at its bottom; the verdict
/// is a dropdown (a click lists what the host offers, a click on a row picks it); the host's refusal stays
/// in the box in the danger colour and the box stays open. Falsified: without `finish_error` the refusal is
/// only in the status row and the box shows nothing; with the verdict back as toggle buttons there is no
/// `rv-verdict-field`.
#[gpui_kit::test]
fn finish_review_is_a_centred_box_with_a_verdict_dropdown_that_keeps_the_refusal(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review_on_overview(cx, &host, &repo);
    g::settle(cx, window);
    let at = g::centre(cx, window, "rv-finish");
    g::click_at(cx, window, at, Default::default());
    g::settle(cx, window);
    assert!(view(cx, &ws).read_with(cx, |v, _| v.finishing()));
    let dialog = g::bounds(cx, window, "rv-finish-dialog");
    let whole = g::bounds(cx, window, "rv-finish-backdrop");
    let mid =
        |b: gpui_kit::Bounds<gpui_kit::Pixels>| (f32::from(b.center().x), f32::from(b.center().y));
    let (dx, dy) = mid(dialog);
    let (wx, wy) = mid(whole);
    assert!(
        (dx - wx).abs() < 2.0 && (dy - wy).abs() < 2.0,
        "centred: {dialog:?} in {whole:?}"
    );
    // Empty, it says why Submit waits.
    let status = view(cx, &ws).read_with(cx, |v, cx| v.finish_status(cx));
    assert_eq!(
        status,
        Some((
            gitpoulpi_i18n::msg::review_view::NOTHING_TO_SUBMIT
                .get()
                .to_string(),
            false
        ))
    );
    // The verdict dropdown.
    let at = g::centre(cx, window, "rv-verdict-field");
    g::click_at(cx, window, at, Default::default());
    g::settle(cx, window);
    assert!(view(cx, &ws).read_with(cx, |v, _| v.verdict_list_open()));
    assert!(
        g::drawn(cx, window, "rv-verdict-row-2"),
        "Comment, Approve, Request changes"
    );
    let at = g::centre(cx, window, "rv-verdict-row-1");
    g::click_at(cx, window, at, Default::default());
    g::settle(cx, window);
    let v = view(cx, &ws);
    assert_eq!(v.read_with(cx, |v, _| v.verdict()), ReviewEvent::Approve);
    assert!(!v.read_with(cx, |v, _| v.verdict_list_open()));
    // The host refuses: the reason is in the box, which stays open.
    *host.refuse.lock().unwrap() = Some("you cannot approve your own pull request".into());
    type_composer(cx, window, &ws, "Looks good");
    let at = g::centre(cx, window, "rv-send");
    g::click_at(cx, window, at, Default::default());
    wait_until(cx, "the host's answer", |cx| {
        !view(cx, &ws).read_with(cx, |v, _| v.is_busy())
    });
    g::settle(cx, window);
    let v = view(cx, &ws);
    assert!(v.read_with(cx, |v, _| v.finishing()), "the box stays open");
    let (text, danger) = v
        .read_with(cx, |v, cx| v.finish_status(cx))
        .expect("a status in the box");
    assert!(danger, "{text}");
    // As the host said it (the terminal's `dialog.message = Some(why)`), and not on the view's status row.
    assert_eq!(
        text,
        gitpoulpi_hosting::Error::Unsupported("you cannot approve your own pull request".into())
            .to_string()
    );
    assert_eq!(
        v.read_with(cx, |v, _| v.message().map(str::to_string)),
        None
    );
    assert!(g::drawn(cx, window, "rv-finish-status"));
}

/// The Files page frames the code as the terminal's diff pane: the file's path, then the Diff view's bar
/// (`↑ ↓ Inline Split Hunks WS Wrap Map Auto ▾`, Inline lit), no cross of the diff's own; Split clicked
/// splits it and lights Split. A file row carries `[ ]`, its change letter and `+a -d`. Falsified: with the
/// bar's Split wired to nothing, the diff stays inline.
#[gpui_kit::test]
fn the_files_page_has_the_diff_views_bar(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    g::settle(cx, window);
    for shown in [
        "rv-code-title",
        "rv-diff-bar",
        "rv-bar-prev-hunk",
        "rv-bar-next-hunk",
        "rv-bar-mode-inline",
        "rv-bar-mode-split",
        "rv-bar-hunks",
        "rv-bar-ws",
        "rv-bar-wrap",
        "rv-bar-map",
        "rv-bar-encoding",
        "rv-viewed-0",
        "rv-file-status-0",
        "rv-file-tail-0",
    ] {
        assert!(g::drawn(cx, window, shown), "{shown}");
    }
    assert!(
        !g::drawn(cx, window, "diff-title"),
        "the diff draws no title row of its own"
    );
    let bar = g::bounds(cx, window, "rv-diff-bar");
    let title = g::bounds(cx, window, "rv-code-title");
    assert!(title.bottom() <= bar.top());
    let v = view(cx, &ws);
    let split =
        |cx: &mut gpui_kit::TestAppContext| v.read_with(cx, |v, cx| v.diff().read(cx).is_split());
    assert!(!split(cx));
    let at = g::centre(cx, window, "rv-bar-mode-split");
    g::click_at(cx, window, at, gpui_kit::Modifiers::default());
    g::settle(cx, window);
    assert!(split(cx), "Split on the bar splits the diff");
}

/// The lit page keeps the accent under the pointer, as the terminal's lit tab (it was drawn in the hover
/// colour, its words lost). Falsified: without the accent hover on the lit tab, the last fill under the
/// pointer is the hover colour.
#[gpui_kit::test]
fn the_lit_page_keeps_the_accent_under_the_pointer(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, _ws) = open_review(cx, &host, &repo);
    let tab = g::bounds(cx, window, "rv-tab-files");
    {
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_mouse_move(tab.center(), None, gpui_kit::Modifiers::default());
        v.run_until_parked();
    }
    g::settle(cx, window);
    let accent = cx.update(|cx| cx.global::<gitpoulpi_desktop::theme::Skin>().accent);
    let last = g::fills(cx, window)
        .into_iter()
        .filter(|p| g::within(&tab, &p.bounds) || g::within(&p.bounds, &tab))
        .filter(|p| p.bounds.contains(&tab.center()))
        .max_by_key(|p| p.index)
        .expect("a fill under the lit tab");
    assert_eq!(last.color, accent, "{last:?}");
}

/// A window too narrow for the whole diff bar puts the least important buttons behind a `⋯` (Encoding, Map
/// and WS first, the hunk arrows last, the terminal UI's priorities); a click on the `⋯` lists them in bar
/// order, then Ignore whitespace (a row of the menu only, so the `⋯` is there at any width), and a row runs
/// what the button's own click runs. Falsified: without the fit the `⋯` holds Ignore whitespace alone.
#[gpui_kit::test]
fn a_narrow_diff_bar_puts_buttons_behind_the_more_button(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    g::settle(cx, window);
    assert!(
        g::drawn(cx, window, "rv-bar-more"),
        "wide: the `⋯` of Ignore whitespace"
    );
    assert!(
        g::drawn(cx, window, "rv-bar-encoding"),
        "wide: every button"
    );
    {
        let v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(gpui_kit::px(640.0), gpui_kit::px(900.0)));
    }
    g::settle(cx, window);
    g::settle(cx, window);
    assert!(g::drawn(cx, window, "rv-bar-more"), "the `⋯` button");
    assert!(g::drawn(cx, window, "rv-bar-prev-hunk"));
    assert!(g::drawn(cx, window, "rv-bar-next-hunk"));
    assert!(!g::drawn(cx, window, "rv-bar-encoding"));
    let at = g::centre(cx, window, "rv-bar-more");
    g::click_at(cx, window, at, gpui_kit::Modifiers::default());
    g::settle(cx, window);
    let v = view(cx, &ws);
    let rows = v
        .read_with(cx, |v, cx| v.bar_more_labels(cx))
        .expect("the list opens");
    assert_eq!(
        rows[rows.len() - 2..],
        [
            "Auto \u{25BE}".to_string(),
            "[ ] Ignore whitespace".to_string()
        ],
        "in bar order, Ignore whitespace last: {rows:?}"
    );
    assert!(g::drawn(cx, window, "rv-bar-more-list"));
    // A row runs the button: the WS row shows the whitespace.
    let ix = rows
        .iter()
        .position(|r| r.contains("WS"))
        .unwrap_or_else(|| panic!("WS is hidden: {rows:?}"));
    let ws_on = |cx: &mut gpui_kit::TestAppContext| {
        v.read_with(cx, |v, cx| v.diff().read(cx).shows_whitespace())
    };
    let before = ws_on(cx);
    let at = g::centre(cx, window, &format!("rv-bar-more-row-{ix}"));
    g::click_at(cx, window, at, gpui_kit::Modifiers::default());
    g::settle(cx, window);
    assert_ne!(ws_on(cx), before, "the hidden WS toggle ran");
    assert!(
        v.read_with(cx, |v, cx| v.bar_more_labels(cx)).is_none(),
        "the list closed"
    );
    // The last row turns Ignore whitespace on, and the row says so next time.
    let ignores = |cx: &mut gpui_kit::TestAppContext| {
        v.read_with(cx, |v, cx| v.diff().read(cx).ignores_whitespace())
    };
    assert!(!ignores(cx), "off by default");
    let at = g::centre(cx, window, "rv-bar-more");
    g::click_at(cx, window, at, gpui_kit::Modifiers::default());
    g::settle(cx, window);
    let last = rows.len() - 1;
    let at = g::centre(cx, window, &format!("rv-bar-more-row-{last}"));
    g::click_at(cx, window, at, gpui_kit::Modifiers::default());
    g::settle(cx, window);
    assert!(ignores(cx), "the Ignore whitespace row ran");
    let at = g::centre(cx, window, "rv-bar-more");
    g::click_at(cx, window, at, gpui_kit::Modifiers::default());
    g::settle(cx, window);
    let rows = v
        .read_with(cx, |v, cx| v.bar_more_labels(cx))
        .expect("the list opens");
    assert_eq!(
        rows.last().map(String::as_str),
        Some("[x] Ignore whitespace")
    );
}

/// The bar's Hunks button off shows the whole file with the hunks in place, as the terminal UI's review
/// without a clone does (`whole.rs`): the new side is read from the host at the request's head, and the
/// lines past the hunk appear. Falsified: with the review not handing the pane its reads, the pane keeps the
/// hunk alone (red).
#[gpui_kit::test]
fn the_hunks_button_off_shows_the_whole_file_read_from_the_host(cx: &mut gpui_kit::TestAppContext) {
    use gitpoulpi_hosting::DiffSide;
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    g::settle(cx, window);
    let v = view(cx, &ws);
    let shows = |cx: &mut gpui_kit::TestAppContext, line| {
        v.read_with(cx, |v, cx| {
            v.diff().read(cx).shows_line(DiffSide::New, line)
        })
    };
    if !v.read_with(cx, |v, cx| v.diff().read(cx).hunks_only()) {
        let at = g::centre(cx, window, "rv-bar-hunks");
        g::click_at(cx, window, at, gpui_kit::Modifiers::default());
        g::settle(cx, window);
    }
    assert!(shows(cx, 4), "the hunk's last line");
    assert!(!shows(cx, 7), "hunks only: line 7 is not in the patch");
    let at = g::centre(cx, window, "rv-bar-hunks");
    g::click_at(cx, window, at, gpui_kit::Modifiers::default());
    wait_until(cx, "the whole file", |cx| {
        cx.run_until_parked();
        g::settle(cx, window);
        shows(cx, 7)
    });
    assert!(shows(cx, 8), "to the end of the file");
    assert!(
        host.calls().iter().any(|c| c == "file src/lib.rs abc123"),
        "read at the request's head: {:?}",
        host.calls()
    );
}

/// A file whose whole text the host cannot give keeps its hunks under the terminal UI's notice "(whole file
/// unavailable: ... - showing only the hunks)" (`render_prepared`), first row of the diff, not a status line
/// the full-window review does not have. Falsified: with the notice left out, the first row is the hunk's
/// header (red).
#[gpui_kit::test]
fn a_whole_file_the_host_cannot_give_leaves_a_notice_over_the_hunks(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    focus_review(cx, window, &ws);
    let v = view(cx, &ws);
    // README.md: the fake host has no text for it.
    key(cx, window, "]");
    cx.run_until_parked();
    assert_eq!(
        v.read_with(cx, |v, cx| v.current_path(cx)).as_deref(),
        Some("README.md")
    );
    g::settle(cx, window);
    if !v.read_with(cx, |v, cx| v.diff().read(cx).hunks_only()) {
        let at = g::centre(cx, window, "rv-bar-hunks");
        g::click_at(cx, window, at, gpui_kit::Modifiers::default());
        g::settle(cx, window);
    }
    let first = |cx: &mut gpui_kit::TestAppContext| -> String {
        v.read_with(cx, |v, cx| {
            v.diff()
                .read(cx)
                .row_pieces(0, 0, cx)
                .into_iter()
                .map(|p| p.0)
                .collect()
        })
    };
    assert!(first(cx).starts_with("@@"), "hunks only: {}", first(cx));
    let at = g::centre(cx, window, "rv-bar-hunks");
    g::click_at(cx, window, at, gpui_kit::Modifiers::default());
    let missing = gitpoulpi_i18n::msg::review_view::API_FILE_MISSING.get();
    let want = gitpoulpi_i18n::msg::diff_content::whole_unavailable(missing).to_string();
    wait_until(cx, "the notice", |cx| {
        cx.run_until_parked();
        g::settle(cx, window);
        first(cx) == want
    });
    // The hunk is still there, under it.
    let second: String = v.read_with(cx, |v, cx| {
        v.diff()
            .read(cx)
            .row_pieces(1, 0, cx)
            .into_iter()
            .map(|p| p.0)
            .collect()
    });
    assert!(second.starts_with("@@"), "{second}");
}

/// A request whose code the host will not give still opens: its host half is there, the status row says
/// "could not read the code of the request: ..." in the warning colour and the Files page (a click on its
/// tab) lists the host's files and says why in red where the code goes, under the clicked file's name, as
/// the terminal UI's review keeps its host half when the code's half fails (`git_err`). Falsified: with the
/// code's failure failing the whole load, the review shows the load error only (red); with the file list
/// built from the code read, it is empty.
#[gpui_kit::test]
fn a_request_whose_code_cannot_be_read_keeps_its_host_half_and_says_why(
    cx: &mut gpui_kit::TestAppContext,
) {
    let mut host = Host::new();
    host.no_code = true;
    let repo = repo();
    let (window, ws) = open_as(cx, &repo, &host, profile());
    hosting::focus_sections(cx, window, &ws);
    hosting::select_item(cx, &ws, "Add the topic");
    key(cx, window, "enter");
    wait_until(cx, "the review", |cx| {
        review(cx, &ws).is_some_and(|v| v.read_with(cx, |v, _| v.loaded().is_some()))
    });
    let v = view(cx, &ws);
    let why = v
        .read_with(cx, |v, _| v.code_err().map(str::to_string))
        .expect("the code's failure is kept");
    assert!(v.read_with(cx, |v, _| v.message().is_none()));
    g::settle(cx, window);
    assert!(g::drawn(cx, window, "review-message"));
    // The status row is a full row of its own: whole (a text line high at least) and above the keys, never
    // painted over by them.
    let (message, footer) = (
        g::bounds(cx, window, "review-message"),
        g::bounds(cx, window, "review-footer"),
    );
    assert!(f32::from(message.size.height) >= 16.0, "{message:?}");
    assert!(
        message.bottom() <= footer.top() + gpui_kit::px(0.5),
        "{message:?} over {footer:?}"
    );
    assert!(
        g::drawn(cx, window, "rv-conversation"),
        "the host's half shows"
    );
    let tab = g::centre(cx, window, "rv-tab-files");
    g::click_at(cx, window, tab, gpui_kit::Modifiers::default());
    g::settle(cx, window);
    assert_eq!(v.read_with(cx, |v, _| v.tab()), Tab::Files);
    // The host's files are listed, with the host's counts.
    for row in ["rv-file-status-0", "rv-file-status-1"] {
        assert!(
            g::drawn(cx, window, row),
            "{row}: the host's files are listed"
        );
    }
    assert!(g::drawn(cx, window, "rv-code-missing"), "{why}");
    let second = g::centre(cx, window, "rv-file-status-1");
    g::click_at(cx, window, second, gpui_kit::Modifiers::default());
    g::settle(cx, window);
    assert_eq!(
        v.read_with(cx, |v, cx| v.diff().read(cx).title()),
        "README.md"
    );
    assert!(g::drawn(cx, window, "rv-code-title"));
    let skin = g::window_skin(cx);
    assert_eq!(g::text_color_of(cx, window, "rv-code-missing"), skin.danger);
}

/// The bar's encoding button opens the encoding list, as the terminal UI's review of a cloned repository
/// does (`open_encoding_menu`), instead of saying a clone is needed: Auto-detect first, then the editor's
/// encodings. A pick reads both sides of the file from the host (the request's base and head) in that
/// encoding and diffs them again. Falsified: with the old refusal back, no list opens (red).
#[gpui_kit::test]
fn the_encoding_button_opens_the_list_and_a_pick_reads_the_file_again(
    cx: &mut gpui_kit::TestAppContext,
) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review(cx, &host, &repo);
    g::settle(cx, window);
    let v = view(cx, &ws);
    let at = g::centre(cx, window, "rv-bar-encoding");
    g::click_at(cx, window, at, gpui_kit::Modifiers::default());
    g::settle(cx, window);
    let labels = v
        .read_with(cx, |v, cx| v.encoding_labels(cx))
        .expect("the encoding list is open");
    assert_eq!(
        labels[0],
        gitpoulpi_i18n::msg::diff_view::ENC_AUTO_DETECT.get()
    );
    assert_eq!(labels.len(), gitpoulpi_core::textconv::ALL.len() + 1);
    let ix = labels
        .iter()
        .position(|l| l == "Windows-1252")
        .expect("Windows-1252 is listed");
    let at = g::centre(cx, window, &format!("rv-encoding-row-{ix}"));
    g::click_at(cx, window, at, gpui_kit::Modifiers::default());
    g::settle(cx, window);
    assert!(v.read_with(cx, |v, cx| v.encoding_labels(cx)).is_none());
    assert_eq!(
        v.read_with(cx, |v, cx| v.diff().read(cx).encoding()),
        Some(gitpoulpi_core::textconv::Charset::Windows1252)
    );
    // Both sides were read at the request's base and head; the fake host gives the same text for both,
    // so the file read again has no change left.
    wait_until(cx, "the file read again", |cx| {
        cx.run_until_parked();
        g::settle(cx, window);
        v.read_with(cx, |v, cx| {
            let d = v.diff().read(cx);
            !d.is_reading() && d.row_count() == 1
        })
    });
    let calls = host.calls();
    assert!(
        calls.iter().any(|c| c == "file src/lib.rs def456")
            && calls.iter().any(|c| c == "file src/lib.rs abc123"),
        "{calls:?}"
    );
    // Back to Auto-detect: the host's own diff again.
    gitpoulpi_link::diff_recode::remember(std::path::Path::new("src/lib.rs"), None);
}

/// In the Overview a code thread's place is a link, as the terminal UI's: a click opens the Files page on
/// that thread (with the way back), and the thread says "unresolved" on its own.
///
/// Falsified: with the place drawn as plain text inside the head's one line, no link is drawn and the
/// click stays on the Overview.
#[gpui_kit::test]
fn a_click_on_a_threads_place_opens_its_code(cx: &mut gpui_kit::TestAppContext) {
    let host = Host::new();
    let repo = repo();
    let (window, ws) = open_review_on_overview(cx, &host, &repo);
    g::settle(cx, window);
    let ix = (0..20)
        .find(|ix| g::drawn(cx, window, &format!("item-thread-place-{ix}")))
        .expect("the code thread's place is drawn");
    assert!(
        g::drawn(cx, window, &format!("item-thread-state-{ix}")),
        "the state word stands on its own"
    );
    let at = g::centre(cx, window, &format!("item-thread-place-{ix}"));
    g::click_at(cx, window, at, Default::default());
    let v = view(cx, &ws);
    wait_until(cx, "the Files page", |cx| {
        v.read_with(cx, |v, _| v.tab() == Tab::Files)
    });
    assert!(
        v.read_with(cx, |v, _| v.can_return()),
        "the way back is offered"
    );
}
