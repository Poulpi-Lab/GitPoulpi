//! The Settings close guard: closing the screen (Esc, the cross, a click outside) asks first when the
//! Workflow draft was edited and not saved. [Go to it] shows the page, [Discard and close] drops the
//! draft and closes, [Cancel] (Esc) keeps Settings as it is. The question is the dialog's `on_cancel`
//! hook: it returns `false` (the dialog stays) while it asks.

use gitpoulpi_i18n::msg::settings_screen as screen;
use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Window};

use super::view::current;
use crate::dialogs::{self, Choice, Spec};

/// Whether Settings may close now. `false`: the question is up (or the draft is being kept).
pub fn may_close(window: &mut Window, cx: &mut App) -> bool {
    let Some(view) = current(cx) else {
        return true;
    };
    if !view.read(cx).workflow_dirty(cx) {
        return true;
    }
    // One question at a time: a second Esc answers the first.
    if dialogs::current(cx).is_some() {
        return false;
    }
    let handle = window.window_handle();
    dialogs::open(
        window,
        cx,
        Spec {
            title: screen::CLOSE_TITLE.get().to_string(),
            lines: vec![screen::CLOSE_WORKFLOW.get().to_string()],
            choices: vec![
                Choice::new(screen::CLOSE_GO_TO.get()),
                Choice::destructive(screen::CLOSE_DISCARD.get()),
                Choice::new(screen::CANCEL.get()),
            ],
            hint: String::new(),
            highlight_first: false,
            yes_no_keys: false,
        },
        move |ix, cx| {
            let Some(view) = current(cx) else { return };
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| match ix {
                    0 => view.update(cx, |v, cx| {
                        v.set_page(gitpoulpi_app::settings::Page::Workflow, window, cx)
                    }),
                    1 => {
                        view.update(cx, |v, _| v.drop_workflow_draft());
                        // The question is closing too: both go.
                        window.close_all_dialogs(cx);
                    }
                    _ => {}
                });
            });
        },
        || {},
    );
    false
}
