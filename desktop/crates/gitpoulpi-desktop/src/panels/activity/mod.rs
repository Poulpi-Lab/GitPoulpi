//! Undo history, Activity Log, background jobs and grouped pushes: the panels the terminal UI opens over
//! its panes, as dialogs of the window.
//!
//! | Module | Role |
//! |--------|------|
//! | `safety_model` | the undo history, Reflog and Lost work views as plain data: rows, selection, what each row can do |
//! | `safety` | the undo-safety panel's state and what its actions do (confirmations, steps, restores) |
//! | `safety_panes` | the Reflog and Lost work views' right-hand panes: the commit header, its files (Path or Tree) and the selected file's hunks |
//! | `safety_render` | painting the panel and its keys, and opening it |
//! | `log_model` | the Activity Log's filters (level, scope) and line texts |
//! | `activity_log` | the Activity Log's state: the Git operations feed and the application log |
//! | `activity_log_render` | painting the Activity Log and its keys, and opening it |
//! | `diagnostics` | the "Copy Diagnostics" block: this window's environment around the shared report layout |
//! | `jobs` | job wording, cancelling, and the jobs panel |
//! | `group` | the progress of a grouped push, per remote |
//! | `resolve` | the questions the link raises: a rejected push, a risky undo, forgetting a blocked entry |
//! | `families` | the palette's generated `Jobs: Cancel <job>` rows and the last-error facts |
//! | `widgets` | the button and tab chips these panels share |

pub mod activity_log;
mod activity_log_render;
pub mod diagnostics;
mod families;
pub mod group;
pub mod jobs;
pub mod log_model;
pub mod resolve;
pub mod safety;
pub mod safety_model;
pub mod safety_panes;
mod safety_render;
pub(crate) mod widgets;

use gpui_kit::App;

pub use activity_log::ActivityView;
pub use activity_log_render::open as open_activity;
pub use jobs::JobsView;
pub use safety::SafetyView;
pub use safety_model::Tab as SafetyTab;
pub use safety_render::open as open_safety;

/// Registers the palette rows this area generates. Call once from `app::init`.
pub fn init(cx: &mut App) {
    safety_render::init(cx);
    activity_log_render::init_keys(cx);
    families::install();
}

/// The view the open undo-safety panel is on (the palette's availability rules read it).
pub fn open_safety_tab(cx: &App) -> Option<SafetyTab> {
    safety::current(cx).map(|v| v.read(cx).tab)
}

/// The open undo-safety panel, if any.
pub fn open_safety_view(cx: &App) -> Option<gpui_kit::Entity<SafetyView>> {
    safety::current(cx)
}

/// What the palette needs to know about the grouped push the link last reported.
pub fn group_state(
    backend: &crate::daemon::Shared,
) -> gitpoulpi_app::palette::vocab::push_group::GroupState {
    match backend.host().group_run() {
        None => Default::default(),
        Some(run) => gitpoulpi_app::palette::vocab::push_group::GroupState {
            run: true,
            paused: false,
            ready: false,
            retry: !run.going() && run.has_retryable(),
        },
    }
}

/// The errors of the repository in front the Activity Log has not shown yet (a page with no repository of
/// its own counts those of the last one in front). Not from inside that workspace's own render.
pub fn unread_errors(cx: &App) -> usize {
    activity_log_render::shown_backend(cx).map_or(0, |b| b.host().unread_errors())
}

/// The `Activity` button at the right end of a footer (the terminal UI's `paint_status_button`): the errors
/// not looked at yet turn it red and count; a click opens the Activity Log. `id` is the element id and the
/// test selector. Every page has one: a repository tab's status line, Home, Radar and Workspaces.
pub fn status_button(
    id: &'static str,
    unread: usize,
    cx: &App,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    use gitpoulpi_i18n::msg;
    use gpui_kit::prelude::FluentBuilder as _;
    use gpui_kit::{
        div, InteractiveElement as _, ParentElement as _, StatefulInteractiveElement as _,
        Styled as _,
    };
    let skin = cx.global::<crate::theme::Skin>();
    div()
        .id(id)
        .flex_none()
        .debug_selector(move || id.into())
        .text_color(if unread > 0 { skin.danger } else { skin.text })
        .when(unread > 0, |d| d.font_weight(gpui_kit::FontWeight::BOLD))
        .cursor_pointer()
        .hover(|d| d.bg(skin.hover))
        .child(if unread > 0 {
            msg::activity_log::button_unread(unread as u64)
        } else {
            msg::activity_log::BUTTON.get().to_string()
        })
        .on_click(|_, window, cx| {
            crate::commands::run_id("nav_prefix.activity_log", window, cx);
        })
}
