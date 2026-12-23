//! GPUI actions the window's menus carry, and the handles the command layer reaches the workspace by.
//!
//! Keys do not come through here: `commands::keys` resolves every keystroke with the shared keymap and
//! runs the command through `commands::run`. What stays is the small set of actions that carry data
//! (a theme, a language, a recent repository, a command id) for the menus built by the toolkit.

use gitpoulpi_i18n::Lang;
use gpui_kit::{Action, App, Context, Entity, Global, SharedString, WeakEntity, Window};
use serde::Deserialize;

use super::workspace::Workspace;
use crate::commands;
use crate::prefs::PrefsStore;
use crate::theme::{self, CurrentTheme, LaneTheme};

#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = gp, no_json)]
pub struct SetTheme(pub SharedString);

#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = gp, no_json)]
pub struct SetLang(pub SharedString);

#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = gp, no_json)]
pub struct SetLaneTheme(pub SharedString);

#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = gp, no_json)]
pub struct OpenRecent(pub SharedString);

/// Runs a command of the registry by its id (`global.palette`, `palette.refresh`, ...).
#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = gp, no_json)]
pub struct RunCommand(pub SharedString);

/// Weak handle to the workspace of the main window.
pub(super) struct WorkspaceHandle(pub WeakEntity<Workspace>);
impl Global for WorkspaceHandle {}

/// The workspace of the main window, once it exists.
pub(crate) fn workspace(cx: &App) -> Option<Entity<Workspace>> {
    cx.try_global::<WorkspaceHandle>()
        .and_then(|h| h.0.upgrade())
}

/// Runs `f` on the workspace from a global action handler. Deferred: an action fires inside the
/// window's own key dispatch, so updating the window again right there would fail.
pub(super) fn with_workspace(
    cx: &mut App,
    f: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) {
    let Some(ws) = workspace(cx) else {
        return;
    };
    let Some(win) = cx.windows().first().copied() else {
        return;
    };
    cx.defer(move |cx| {
        let _ = win.update(cx, move |_, window, cx| {
            ws.update(cx, |ws, cx| f(ws, window, cx));
        });
    });
}

/// Re-applies the current theme (after the lane palette changed, for instance).
fn reapply_theme(cx: &mut App) {
    let slug = cx.global::<CurrentTheme>().0.clone();
    theme::apply(&theme::find_preset(&slug), cx);
}

/// Shows a theme without keeping it (a picker's highlight): the whole window repaints in it.
pub fn preview_theme(slug: &str, cx: &mut App) {
    let slug = PrefsStore::get(cx).resolve_theme(slug);
    theme::apply(&theme::find_preset(&slug), cx);
    PrefsStore::touch(cx);
}

/// Puts the stored theme back after a preview.
pub fn restore_theme(cx: &mut App) {
    let slug = PrefsStore::get(cx).theme_slug();
    preview_theme(&slug, cx);
}

/// Shows the interface in a language without keeping it (a picker's highlight): every text is drawn again.
pub fn preview_language(lang: Lang, cx: &mut App) {
    gitpoulpi_i18n::set(lang);
    crate::zoom::sync_theme(cx);
    PrefsStore::touch(cx);
}

/// Puts the stored language back after a preview.
pub fn restore_language(cx: &mut App) {
    let lang = PrefsStore::get(cx).language();
    preview_language(lang, cx);
}

/// Shows a graph colour palette without keeping it (`None` follows the theme).
pub fn preview_lane_theme(slug: Option<&str>, cx: &mut App) {
    let choice = slug.filter(|s| *s != "theme").map(str::to_string);
    cx.set_global(LaneTheme(choice));
    reapply_theme(cx);
    PrefsStore::touch(cx);
}

/// Puts the stored graph colour palette back after a preview.
pub fn restore_lane_theme(cx: &mut App) {
    let lane = PrefsStore::get(cx).lane_theme();
    preview_lane_theme(lane.as_deref(), cx);
}

/// Switches to a theme and remembers the choice.
pub fn set_theme(slug: &str, cx: &mut App) {
    // `system` is stored as such and follows the desktop's appearance.
    let system = gitpoulpi_config::theme::canonical_slug(slug) == gitpoulpi_config::THEME_SYSTEM;
    let spec = theme::find_preset(&PrefsStore::get(cx).resolve_theme(slug));
    theme::apply(&spec, cx);
    let stored = if system {
        gitpoulpi_config::THEME_SYSTEM
    } else {
        spec.slug.as_str()
    };
    PrefsStore::set_theme(cx, stored);
    PrefsStore::touch(cx);
}

/// Switches the UI language and remembers the choice.
pub fn set_language(lang: Lang, cx: &mut App) {
    gitpoulpi_i18n::set(lang);
    PrefsStore::set_language(cx, lang);
    crate::zoom::sync_theme(cx);
    // Every view that keeps texts (the Settings rows, the palette's values) takes them again.
    PrefsStore::touch(cx);
}

/// Switches the graph colour palette (`"theme"` follows the theme) and remembers the choice.
pub fn set_lane_theme(slug: &str, cx: &mut App) {
    let choice = if slug == "theme" {
        None
    } else {
        Some(slug.to_string())
    };
    cx.set_global(LaneTheme(choice.clone()));
    PrefsStore::set_lane_theme(cx, choice.as_deref());
    reapply_theme(cx);
    // The lane colour indices come from the layout, so a repaint is all that is needed.
    PrefsStore::touch(cx);
}

/// Registers the global handlers. Call once at startup.
pub fn init(cx: &mut App) {
    cx.on_action(|a: &SetTheme, cx| set_theme(a.0.as_ref(), cx));
    cx.on_action(|a: &SetLaneTheme, cx| set_lane_theme(a.0.as_ref(), cx));
    cx.on_action(|a: &SetLang, cx| {
        if let Some(l) = gitpoulpi_i18n::SHIPPED
            .iter()
            .copied()
            .find(|l| l.native_name() == a.0.as_ref())
        {
            set_language(l, cx);
        }
    });
    cx.on_action(|a: &OpenRecent, cx| {
        super::tabs::open_in_tab(std::path::PathBuf::from(a.0.as_ref()), cx);
    });
    cx.on_action(|a: &RunCommand, cx| {
        let id = a.0.to_string();
        let Some(win) = cx.windows().first().copied() else {
            return;
        };
        cx.defer(move |cx| {
            let _ = win.update(cx, move |_, window, cx| {
                commands::run_id(&id, window, cx);
            });
        });
    });
}
