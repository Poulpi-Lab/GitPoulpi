//! Every menu of the window looks and answers like the terminal UI's `context_menu.rs`, driven with real
//! gestures: a grayed row says why inline and the arrows step over it (a branch's menu), the toolbar's
//! Pull and Push dropdowns open above their arrow with the terminal UI's caption and key hint, a menu of the
//! menu bar ends with its rows (no strip, no cross), and a confirmation is the terminal UI's centred
//! "Confirm" box with the action's own verb, answered by `y` / `n`.

use crate::commit_ops_common::{oid, oid_of_head, press, wait_until};
use crate::gesture_common::{bounds, centre, click_at, drawn, right_click_at, settle};
use crate::tabs_common::*;

use gitpoulpi_desktop::panels::refs::SectionKind;
use gpui_kit::component::WindowExt as _;
use gpui_kit::{AppContext as _, Modifiers, TestAppContext};

// -- F14: a grayed row says why ----------------------------------------------------------------------------

#[gpui_kit::test]
fn a_grayed_branch_row_says_why_inline_and_the_arrows_step_over_it(cx: &mut TestAppContext) {
    let repo = repo_with(3);
    // `other` is where the checked-out branch is: both fast-forwards are "already there".
    repo.git(&["branch", "other"]);
    let w = open_on(cx, repo.root());
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, 3);
    let row =
        crate::gesture_common::refs_row_centre(cx, w.window, &ws, SectionKind::Local, "other");
    right_click_at(cx, w.window, row);
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the branch menu opens");
    let (n, grayed, texts) = menu.read_with(cx, |m, _| {
        let n = m.labels().len();
        let grayed: Vec<usize> = (0..n).filter(|&i| m.refusal(i).is_some()).collect();
        let texts: Vec<String> = (0..n).map(|i| m.shown_label(i)).collect();
        (n, grayed, texts)
    });
    assert!(
        !grayed.is_empty(),
        "the fast-forward rows are grayed: {texts:?}"
    );
    for &i in &grayed {
        let why = menu.read_with(cx, |m, _| m.refusal(i).unwrap());
        if !why.is_empty() {
            assert!(
                texts[i].ends_with(&format!("({why})")),
                "the row says why: {:?}",
                texts[i]
            );
        }
    }
    // Down walks every row once and never stops on a grayed one.
    for _ in 0..n {
        press(cx, w.window, "down");
        let at = menu.read_with(cx, |m, _| m.selected());
        assert!(
            !grayed.contains(&at),
            "Down stopped on grayed row {at}: {texts:?}"
        );
    }
    // No caption cross: the caption is the branch's name.
    assert_eq!(
        menu.read_with(cx, |m, _| m.caption()),
        Some("other".to_string())
    );
    press(cx, w.window, "escape");
    assert!(
        ws.read_with(cx, |ws, _| ws.ref_menu().is_none()),
        "Esc closes it"
    );
}

// -- F7: the toolbar's dropdowns -------------------------------------------------------------------------

#[gpui_kit::test]
fn the_pull_and_push_dropdowns_open_above_their_arrow_with_caption_and_key(
    cx: &mut TestAppContext,
) {
    let repo = repo_with(2);
    let (_remote_dir, remote) = bare_remote();
    repo.git(&["remote", "add", "origin", remote.to_str().unwrap()]);
    let w = open_on(cx, repo.root());
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, 2);
    let window = w.window;
    for (arrow, button, title) in [
        (
            "tb-pull-arrow",
            "tb-pull",
            gitpoulpi_i18n::msg::remotes::PULL_TITLE.get().to_string(),
        ),
        ("tb-push-arrow", "tb-push", {
            let head = repo.git(&["branch", "--show-current"]).trim().to_string();
            gitpoulpi_i18n::msg::remotes::push_to_title(&head)
        }),
    ] {
        let a = bounds(cx, window, arrow);
        let b = bounds(cx, window, button);
        click_at(cx, window, a.center(), Modifiers::default());
        settle(cx, window);
        let menu = ws
            .read_with(cx, |ws, _| ws.ref_menu().cloned())
            .unwrap_or_else(|| panic!("{arrow} opens its menu"));
        assert_eq!(menu.read_with(cx, |m, _| m.caption()), Some(title.clone()));
        // Above the toolbar: neither the arrow nor its button is covered.
        let first = bounds(cx, window, &format!("{button}-row-0"));
        let n = menu.read_with(cx, |m, _| m.labels().len());
        let last = bounds(cx, window, &format!("{button}-row-{}", n - 1));
        assert!(
            last.bottom() <= a.top() + gpui_kit::px(1.0),
            "{arrow}: {last:?} over {a:?}"
        );
        assert!(first.top() < b.top());
        assert!(
            (first.left() - a.left()).abs() < gpui_kit::px(12.0),
            "{arrow}: the menu's left edge is at the arrow"
        );
        if button == "tb-pull" {
            // The terminal UI's key hint on "Pull all branches".
            let all = gitpoulpi_i18n::msg::remotes::PULL_ALL_BRANCHES.get();
            let keyed = menu.read_with(cx, |m, _| {
                let ix = m.labels().iter().position(|l| l.ends_with(all)).unwrap();
                m.key_of(ix)
            });
            let want = gitpoulpi_app::keymap::current()
                .shown(gitpoulpi_app::keymap::Action::GitPullAllBranches);
            assert_eq!(keyed, (!want.is_empty()).then_some(want));
        }
        press(cx, window, "escape");
        assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));
    }
}

// -- F34: the menu bar's menus -----------------------------------------------------------------------------

#[gpui_kit::test]
fn a_menu_bar_menu_ends_with_its_rows(cx: &mut TestAppContext) {
    let repo = repo_with(1);
    let w = open_on(cx, repo.root());
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, 1);
    press(cx, w.window, "f10");
    settle(cx, w.window);
    let popup = bounds(cx, w.window, "gp-menu-popup");
    let items = bounds(cx, w.window, "gp-menu-panels");
    // Only the frame's border below the rows: no strip, no cross.
    assert!(
        popup.bottom() - items.bottom() <= gpui_kit::px(2.0),
        "{popup:?} ends below {items:?}"
    );
    press(cx, w.window, "escape");
}

// -- F32: the confirmation box -----------------------------------------------------------------------------

#[gpui_kit::test]
fn a_hard_reset_from_the_menu_asks_in_the_terminal_uis_confirm_box(cx: &mut TestAppContext) {
    let repo = repo_with(3);
    let w = open_on(cx, repo.root());
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, 3);
    let window = w.window;
    let tip = oid_of_head(&repo);
    let target = oid(&repo, "HEAD~1");
    let open_reset_hard = |cx: &mut TestAppContext| {
        let ix = ws.read_with(cx, |ws, cx| ws.log.read(cx).row_of(target).unwrap());
        let at = centre(cx, window, &format!("log-row-{ix}"));
        right_click_at(cx, window, at);
        settle(cx, window);
        // Reset ... > Hard, by its rows.
        let labels = ws.read_with(cx, |ws, cx| {
            ws.log.read(cx).menu().unwrap().read(cx).labels()
        });
        let head = repo.git(&["branch", "--show-current"]).trim().to_string();
        let reset = gitpoulpi_i18n::msg::menu_log::reset_to(&head);
        let steps = labels.iter().position(|l| *l == reset).unwrap();
        for _ in 0..steps {
            press(cx, window, "down");
        }
        press(cx, window, "right");
        press(cx, window, "end enter");
    };
    open_reset_hard(cx);
    let view = cx
        .update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .expect("the reset asks first");
    let (title, choices) = view.read_with(cx, |v, _| {
        (
            v.spec().title.clone(),
            v.spec()
                .choices
                .iter()
                .map(|c| c.label.clone())
                .collect::<Vec<_>>(),
        )
    });
    assert_eq!(title, gitpoulpi_i18n::msg::overlays::CONFIRM_TITLE.get());
    assert_eq!(
        choices,
        [
            gitpoulpi_app::confirm_word::ConfirmWord::Reset
                .get()
                .to_string(),
            gitpoulpi_i18n::msg::dialog::CANCEL.get().to_string()
        ]
    );
    // The buttons, without numbers, sit in the middle of the box (the box itself is centred in the window
    // by the toolkit's `Dialog::centered`, checked on the real window).
    let frame = bounds(cx, window, "choice-view");
    let (yes, no) = (
        bounds(cx, window, "choice-0"),
        bounds(cx, window, "choice-1"),
    );
    let (left, right) = (yes.left() - frame.left(), frame.right() - no.right());
    assert!(
        (left - right).abs() < gpui_kit::px(12.0),
        "the buttons are centred: {left:?} left, {right:?} right"
    );
    let focused = cx
        .update_window(window, |_, w, cx| {
            gpui_kit::Focusable::focus_handle(view.read(cx), cx).is_focused(w)
        })
        .unwrap();
    assert!(focused, "the box has the keyboard");
    // `n` cancels, `y` confirms.
    press(cx, window, "n");
    let open = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, w, cx| w.has_active_dialog(cx))
            .unwrap()
    };
    assert!(!open(cx), "n closed the box");
    assert_eq!(oid_of_head(&repo), tip, "n moved nothing");
    open_reset_hard(cx);
    press(cx, window, "y");
    wait_until(cx, "the hard reset", |_| oid_of_head(&repo) == target);
    assert!(!drawn(cx, window, "choice-view"));
}
