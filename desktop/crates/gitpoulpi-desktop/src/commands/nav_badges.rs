//! The badges a pending `Ctrl+N` hands the sub-panes (the terminal UI's `FocusTarget` flags): every pane
//! the key can focus gets one character, in a fixed order, `1`-`9` then letters, from the same
//! `assign_navigation_badges` the terminal UI uses; pressing that character focuses the pane.
//!
//! The workspace publishes the targets it shows while a prefix waits ([`publish`]); the panes read their own
//! character while they paint ([`char_for`]) and draw the flag ([`chip`]); the key handler resolves a typed
//! character ([`target_of`]).

use gitpoulpi_app::prefix_hint::assign_navigation_badges;
use gpui_kit::{
    div, px, App, Global, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
};

use gitpoulpi_app::palette::vocab::status_pane::StatusSection;

use crate::panels::refs::SectionKind;
use crate::theme::Skin;
use crate::zoom::zpx;

/// A sub-pane `Ctrl+N` can send the keyboard to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTarget {
    /// The Refs pane's filter field.
    RefsFilter,
    /// One section of the Refs pane.
    Refs(SectionKind),
    /// The Log (or the view that replaced it).
    Log,
    /// The commit column left of the Diff / File View / Blame: the arrows then pick a commit.
    CommitColumn,
    /// One of the working changes' lists (Unstaged / Staged Files).
    StatusSection(StatusSection),
    /// The commit form's Summary field.
    ComposerSummary,
    /// The commit's changed files list (the keyboard goes to it).
    CommitFiles,
    /// The Path / Tree toggle of the commit's files (an action badge: the key flips it).
    CommitPathTree,
    /// The sort toggle of the commit's files (an action badge).
    CommitSort,
    /// The View all files checkbox (an action badge).
    CommitViewAll,
    /// The commit's Filter files field.
    CommitFilter,
}

#[derive(Default)]
struct Badges(Vec<(char, NavTarget)>);
impl Global for Badges {}

/// Hands out the badges for `targets` (in order) while the navigation prefix waits, else none.
pub fn publish(targets: &[NavTarget], cx: &mut App) {
    let next = if super::keys::nav_pending(cx) {
        assign_navigation_badges(targets)
    } else {
        Vec::new()
    };
    if cx.try_global::<Badges>().map(|b| &b.0) != Some(&next) {
        cx.set_global(Badges(next));
    }
}

/// Every badge handed out this frame (the side panes' cache key, `util::pane_cache`).
pub fn published(cx: &App) -> Vec<(char, NavTarget)> {
    cx.try_global::<Badges>()
        .map(|b| b.0.clone())
        .unwrap_or_default()
}

/// The character `target` was handed.
pub fn char_for(target: NavTarget, cx: &App) -> Option<char> {
    cx.try_global::<Badges>()?
        .0
        .iter()
        .find(|(_, t)| *t == target)
        .map(|(c, _)| *c)
}

/// The pane a typed character names.
pub fn target_of(c: char, cx: &App) -> Option<NavTarget> {
    cx.try_global::<Badges>()?
        .0
        .iter()
        .find(|(b, _)| *b == c)
        .map(|(_, t)| *t)
}

/// The flag drawn on a pane's top left corner.
pub fn chip(c: char, skin: &Skin) -> impl IntoElement {
    div()
        .absolute()
        .debug_selector(move || format!("nav-badge-{c}"))
        .top(px(0.))
        .left(px(0.))
        .min_w(zpx(16.0))
        .h(zpx(16.0))
        .px(zpx(4.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(zpx(2.0))
        .bg(skin.accent)
        .text_color(skin.on_button)
        .text_xs()
        .font_weight(gpui_kit::FontWeight::BOLD)
        .child(c.to_string())
}
