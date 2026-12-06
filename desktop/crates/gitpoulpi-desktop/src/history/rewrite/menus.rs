//! The workbench's small dropdowns, the terminal UI's `Popup::Scope`, `Popup::Refs`, `Popup::Save` and
//! `Popup::Filter` (`crates/gitpoulpi-tui/src/rewrite_view/popup.rs`): the scope kinds under "Scope", the
//! checklist of branches and tags of a refs scope, the two places Save writes to and the commits the Commits
//! tab lists. One is open at a time; the arrows move the highlight, Enter picks it (a ref's row is ticked by
//! Enter or Space and the list stays open), Esc or a click outside closes it.

use gitpoulpi_session::RecipePlace;
use gpui_kit::{Context, Window};

use super::scope::{self, RefChoice, ScopeKind};
use super::RewriteView;

impl RewriteView {
    pub fn scope_menu_open(&self) -> bool {
        self.scope_menu.is_some()
    }

    pub fn save_menu_open(&self) -> bool {
        self.save_menu.is_some()
    }

    pub fn refs_menu_open(&self) -> bool {
        self.refs_menu.is_some()
    }

    pub fn filter_menu_open(&self) -> bool {
        self.filter_menu.is_some()
    }

    /// Whether any dropdown of the workbench is open.
    pub fn any_menu_open(&self) -> bool {
        self.add_menu.is_some()
            || self.choice_menu.is_some()
            || self.load_menu.is_some()
            || self.scope_menu.is_some()
            || self.save_menu.is_some()
            || self.refs_menu.is_some()
            || self.filter_menu.is_some()
    }

    /// A press outside the open dropdown closes it (the terminal UI's `PopupShield`, which takes that
    /// press: it does nothing else).
    pub fn dismiss_menus(&mut self, cx: &mut Context<Self>) {
        if let Some(name) = self.open_menu_name() {
            self.menu_closed_at = Some((std::time::Instant::now(), name));
            self.close_menus(cx);
        }
    }

    /// Which dropdown is open, by name.
    fn open_menu_name(&self) -> Option<&'static str> {
        [
            (self.add_menu.is_some(), "add"),
            (self.choice_menu.is_some(), "choice"),
            (self.load_menu.is_some(), "load"),
            (self.scope_menu.is_some(), "scope"),
            (self.save_menu.is_some(), "save"),
            (self.refs_menu.is_some(), "refs"),
            (self.filter_menu.is_some(), "filter"),
        ]
        .into_iter()
        .find_map(|(open, name)| open.then_some(name))
    }

    /// Whether a press outside closed dropdown `name` a moment ago: the click on its own toggle that press
    /// ends must not open it again. Another dropdown's toggle opens at once.
    pub(super) fn menu_just_closed(&mut self, name: &'static str) -> bool {
        self.menu_closed_at.take().is_some_and(|(t, closed)| {
            closed == name && t.elapsed() < std::time::Duration::from_millis(400)
        })
    }

    /// The kinds the Scope dropdown lists.
    pub fn scope_kinds(&self) -> Vec<ScopeKind> {
        scope::kinds_offered(&self.scope_ctx, &self.recipe)
    }

    /// The rows of the branches and tags checklist.
    pub fn ref_choices(&self) -> Vec<RefChoice> {
        scope::ref_choices(&self.recipe, &self.scope_ctx)
    }

    /// Opens (or closes) the Scope dropdown, the kind in force highlighted.
    pub fn toggle_scope_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu_just_closed("scope") {
            return;
        }
        let open = self.scope_menu.is_some();
        self.close_all_menus();
        if !open {
            let kinds = self.scope_kinds();
            let at = kinds
                .iter()
                .position(|k| Some(*k) == self.scope_kind())
                .unwrap_or(0);
            self.scope_menu = Some(at);
        }
        cx.notify();
    }

    /// Opens (or closes) the Save dropdown.
    pub fn toggle_save_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu_just_closed("save") {
            return;
        }
        let open = self.save_menu.is_some();
        self.close_all_menus();
        if !open {
            self.save_menu = Some(0);
        }
        cx.notify();
    }

    /// Opens (or closes) the Load dropdown.
    pub fn toggle_load_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu_just_closed("load") {
            return;
        }
        if self.load_menu.is_some() {
            self.close_menus(cx);
        } else {
            self.open_load(cx);
        }
    }

    /// Opens (or closes) the checklist of a refs scope ("Choose branches and tags...").
    pub fn toggle_refs_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu_just_closed("refs") {
            return;
        }
        let open = self.refs_menu.is_some();
        self.close_all_menus();
        if !open && self.scope_kind() == Some(ScopeKind::Refs) && !self.ref_choices().is_empty() {
            self.refs_menu = Some(0);
        }
        cx.notify();
    }

    /// Opens (or closes) the Commits tab's Filter dropdown, the filter in force highlighted.
    pub fn toggle_filter_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu_just_closed("filter") {
            return;
        }
        let open = self.filter_menu.is_some();
        self.close_all_menus();
        if !open {
            let at = super::ROW_FILTERS
                .iter()
                .position(|(f, _)| *f == self.rows.filter)
                .unwrap_or(0);
            self.filter_menu = Some(at);
        }
        cx.notify();
    }

    /// Row `at` of the Filter dropdown picked.
    pub fn pick_filter(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some((filter, _)) = super::ROW_FILTERS.get(at) {
            self.set_row_filter(*filter, cx);
        }
    }

    /// Row `at` of the Scope dropdown picked: that kind in force, the dropdown closed.
    pub fn pick_scope(&mut self, at: usize, cx: &mut Context<Self>) {
        self.scope_menu = None;
        if let Some(kind) = self.scope_kinds().get(at).copied() {
            self.set_scope_kind(kind, cx);
        }
        cx.notify();
    }

    /// Row `at` of the Save dropdown picked: 0 the repository (shared), 1 only for me.
    pub fn pick_save(&mut self, at: usize, cx: &mut Context<Self>) {
        self.save_menu = None;
        self.save(
            if at == 0 {
                RecipePlace::Shared
            } else {
                RecipePlace::Mine
            },
            cx,
        );
    }

    /// Row `at` of the checklist ticked or unticked; the checklist stays open on it.
    pub fn pick_ref(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(choice) = self.ref_choices().get(at) {
            if scope::toggle_ref(&mut self.recipe, &choice.name) {
                self.touch();
            }
            self.refs_menu = Some(at);
        }
        cx.notify();
    }

    /// The keys of an open Scope, Save or refs dropdown; `true` when one is open and used the key.
    pub(super) fn small_menu_key(
        &mut self,
        key: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let (at, n) = if let Some(at) = self.scope_menu {
            (at, self.scope_kinds().len())
        } else if let Some(at) = self.save_menu {
            (at, 2)
        } else if let Some(at) = self.refs_menu {
            (at, self.ref_choices().len())
        } else if let Some(at) = self.filter_menu {
            (at, super::ROW_FILTERS.len())
        } else {
            return false;
        };
        let last = n.saturating_sub(1);
        let moved = match key {
            "up" => Some(at.saturating_sub(1)),
            "down" => Some((at + 1).min(last)),
            "escape" => {
                self.close_all_menus();
                None
            }
            "space" if self.refs_menu.is_none() => return false,
            "enter" | "space" => {
                if self.scope_menu.is_some() {
                    self.pick_scope(at, cx);
                } else if self.save_menu.is_some() {
                    self.pick_save(at, cx);
                } else if self.filter_menu.is_some() {
                    self.pick_filter(at, cx);
                } else {
                    self.pick_ref(at, cx);
                }
                None
            }
            _ => return false,
        };
        if let Some(to) = moved {
            if self.scope_menu.is_some() {
                self.scope_menu = Some(to);
            } else if self.save_menu.is_some() {
                self.save_menu = Some(to);
            } else if self.filter_menu.is_some() {
                self.filter_menu = Some(to);
            } else {
                self.refs_menu = Some(to);
            }
        }
        cx.notify();
        true
    }
}
