//! The Refs pane's own commands: clear the filter, the hierarchy view, mark a ref and drop it on another,
//! fold below a folder, move between sections, and show or hide sections (a checklist form).
//!
//! The rules are shared (`gitpoulpi_app::refs_sections`, `ref_drop`); the choice of whose set it is lives
//! in `prefs::sidebar`.

use std::collections::HashSet;

use gitpoulpi_app::keymap::{self, Action as KeyAction};
use gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection;
use gitpoulpi_app::refs_sections::{can_hide, effective_hidden, set_worktrees_shown};
use gitpoulpi_i18n::msg;
use gpui_kit::{Context, Focusable as _, Window};

use super::Workspace;
use crate::commands::refs_pane_ops::RefsPaneOp;
use crate::daemon::refs_ops as rules;

use crate::panels::refs::SectionKind;
use crate::prefs::sidebar;

fn on_off(on: bool) -> String {
    if on {
        msg::sidebar::STATE_ON.get().to_string()
    } else {
        msg::sidebar::STATE_OFF.get().to_string()
    }
}

impl Workspace {
    /// Runs a Refs pane command.
    pub fn run_refs_pane_op(
        &mut self,
        op: RefsPaneOp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match op {
            RefsPaneOp::ClearFilter => self.refs.update(cx, |r, cx| r.clear_filter(window, cx)),
            RefsPaneOp::ToggleHierarchy => {
                let on = self.refs.update(cx, |r, cx| r.toggle_hierarchy(cx));
                // Saved after this update: the write re-reads the settings of every window.
                cx.defer(move |cx| {
                    let state = on_off(on);
                    let saved = crate::prefs::PrefsStore::set_setting(
                        cx,
                        "desktop.ui.ref_tree",
                        if on { "true" } else { "false" },
                    );
                    let said = match saved {
                        Ok(()) => msg::sidebar::ref_tree_saved(state),
                        Err(why) => msg::sidebar::ref_tree_not_saved(state, why),
                    };
                    crate::commands::status::set(cx, said);
                });
            }
            RefsPaneOp::FoldBelow { expand } => {
                if !self.refs.update(cx, |r, cx| r.fold_below(expand, cx)) {
                    self.say(msg::input::SELECT_FOLDER_ROW.get(), cx);
                }
            }
            RefsPaneOp::MarkDrop => self.mark_drop(cx),
            RefsPaneOp::DropMarked => self.drop_marked(window, cx),
            RefsPaneOp::FocusSection(section) => self.focus_section(section, window, cx),
            RefsPaneOp::StepSection(delta) => {
                if !self.refs.update(cx, |r, cx| r.step_section(delta, cx)) {
                    self.say(msg::sidebar::NONE.get(), cx);
                }
                self.refs.read(cx).focus_handle(cx).focus(window, cx);
            }
            RefsPaneOp::ToggleSection(section) => self.toggle_section_shown(section, cx),
            RefsPaneOp::ShowWorktrees => self.show_worktrees(window, cx),
            RefsPaneOp::SectionsMenu => {
                // The terminal UI opens it under the pane's top left, not at the selected row.
                let at = self
                    .refs
                    .read(cx)
                    .pane_top_origin()
                    .unwrap_or_else(|| self.menu_origin(cx));
                self.open_sections_menu(at, window, cx)
            }
            RefsPaneOp::MaximizeSection(section) => {
                let kind = section
                    .and_then(SectionKind::of_section)
                    .or_else(|| self.refs.read(cx).active_kind());
                if let Some(kind) = kind {
                    // Palette: the pane is shown, the keyboard goes to it.
                    self.show_left = true;
                    self.refs.update(cx, |r, cx| r.toggle_maximize(kind, cx));
                    self.refs.read(cx).focus_handle(cx).focus(window, cx);
                }
            }
            RefsPaneOp::HideAllInSection { section, hide } => {
                let kind = section
                    .and_then(SectionKind::of_section)
                    .or_else(|| self.refs.read(cx).active_kind());
                let done = kind.is_some_and(|k| {
                    self.refs
                        .update(cx, |r, cx| r.set_section_hidden(k, hide, cx))
                });
                if !done {
                    self.say(msg::sidebar::SECTION_NO_REFS.get(), cx);
                }
            }
            RefsPaneOp::MoveSection { section, delta } => {
                // The named section, else the one with the keyboard: a hosting list (PULL REQUESTS,
                // ISSUES) moves like a Refs section.
                let hosting_focused = self.refs.read(cx).hosting_focused(window, cx);
                let target =
                    section.or_else(|| self.refs.read(cx).active_section(hosting_focused, cx));
                let Some(target) = target else {
                    return self.say(msg::sidebar::NONE.get(), cx);
                };
                // Palette: the pane is shown, the keyboard goes to it.
                self.show_left = true;
                if !self
                    .refs
                    .update(cx, |r, cx| r.move_section(target, delta, cx))
                {
                    let why = if delta < 0 {
                        msg::sidebar::WHY_FIRST_SECTION.get()
                    } else {
                        msg::sidebar::WHY_LAST_SECTION.get()
                    };
                    self.say(why, cx);
                }
                // The keyboard stays on the hosting lists when they had it.
                if section.is_none() && !hosting_focused {
                    self.refs.read(cx).focus_handle(cx).focus(window, cx);
                }
            }
            RefsPaneOp::ResetSectionOrder => {
                self.refs.update(cx, |r, cx| r.reset_section_order(cx));
                self.say(msg::sidebar::SECTION_ORDER_RESET_DONE.get(), cx);
            }
            RefsPaneOp::ResetSections => {
                let root = self.backend.repo_root();
                match sidebar::reset(cx, &root) {
                    Ok(set) => {
                        self.refs.update(cx, |r, cx| r.set_hidden_sections(set, cx));
                        self.say(msg::sidebar::SECTIONS_RESET_DONE.get(), cx);
                    }
                    Err(why) => self.say(why, cx),
                }
            }
            RefsPaneOp::UseSectionsForAll => {
                let root = self.backend.repo_root();
                let set = self.refs.read(cx).hidden_sections().clone();
                match sidebar::use_for_all(cx, &root, &set) {
                    Ok(()) => self.say(msg::sidebar::SECTIONS_FOR_ALL_DONE.get(), cx),
                    Err(why) => self.say(why, cx),
                }
            }
        }
    }

    // -- mark and drop ---------------------------------------------------------------------------------

    /// The ref the mark and drop commands act on: the selected row of the Log's `+N` popup while it is
    /// open (it names one of the refs the Ref column hides), else the Refs pane's selection.
    fn mark_drop_target(&self, cx: &gpui_kit::App) -> Option<crate::ref_target::RefTarget> {
        self.log
            .read(cx)
            .popup_target()
            .or_else(|| self.refs.read(cx).selected_target())
    }

    fn mark_drop(&mut self, cx: &mut Context<Self>) {
        let Some(selected) = self.mark_drop_target(cx) else {
            return self.say(msg::input::SELECT_REF_REFS.get(), cx);
        };
        let name = selected.name().to_string();
        if self.repo.ref_mark.as_ref() == Some(&selected) {
            self.repo.ref_mark = None;
            return self.say(msg::input::ref_drop_mark_cleared(&name), cx);
        }
        let key = keymap::current().shown(KeyAction::RefsDropMarked);
        self.repo.ref_mark = Some(selected);
        self.say(msg::input::ref_marked_for_drop(&name, key), cx);
    }

    /// Lets go of the marked ref on the selected one: the menu a drag would open. The mark is spent once
    /// the menu is up; a pair that offers nothing keeps it so another target can be tried.
    fn drop_marked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(source) = self.repo.ref_mark.clone() else {
            return self.say(msg::input::NO_REF_MARKED.get(), cx);
        };
        let on_popup = self.log.read(cx).popup_target().is_some();
        let Some(target) = self.mark_drop_target(cx) else {
            return self.say(msg::input::SELECT_REF_REFS.get(), cx);
        };
        // A branch whose remote-tracking twin sits on the same commit is the combined pill of the Log: the
        // keyboard route offers the same joined menu as the drag.
        let snap = self.snapshot(cx);
        let combined = rules::Combined {
            source: rules::pill_is_combined(&snap, &source),
            target: rules::pill_is_combined(&snap, &target),
        };
        if !rules::drop_is_valid_combined(&snap, &source, &target, combined) {
            let text = if source == target {
                msg::input::nothing_to_do(source.name(), target.name())
            } else {
                msg::input::drop_marked_refused(target.name(), source.name())
            };
            return self.say(text, cx);
        }
        let at = self.menu_origin(cx);
        self.open_drop_menu(source, target, combined, at, window, cx);
        if self.ref_menu().is_some() {
            self.repo.ref_mark = None;
            // The popup row was the target: the drop menu takes over from the popup.
            if on_popup {
                self.log.update(cx, |l, cx| l.close_ref_popup(cx));
            }
        }
    }

    // -- sections --------------------------------------------------------------------------------------

    fn focus_section(
        &mut self,
        section: SidebarSection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(kind) = SectionKind::of_section(section) else {
            return self.say(msg::sidebar::NONE.get(), cx);
        };
        self.show_left = true;
        self.refs.read(cx).focus_handle(cx).focus(window, cx);
        if !self.refs.update(cx, |r, cx| r.focus_section(kind, cx)) {
            self.say(msg::sidebar::NONE.get(), cx);
        }
    }

    fn available(&self, cx: &gpui_kit::App) -> Vec<SidebarSection> {
        let refs = self.refs.read(cx);
        let hosting = refs.hosting().read(cx).ui().view().sections_visible();
        refs.available_sections(hosting)
    }

    /// Stores `set` where the scope says and shows it. `Err` is the line to say.
    fn apply_sections(
        &mut self,
        set: HashSet<SidebarSection>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let root = self.backend.repo_root();
        sidebar::store(cx, &root, &set)?;
        self.refs.update(cx, |r, cx| r.set_hidden_sections(set, cx));
        Ok(())
    }

    /// The palette's `Show/Hide <section>` rows. The last shown section stays.
    fn toggle_section_shown(&mut self, section: SidebarSection, cx: &mut Context<Self>) {
        let (mut set, linked) = {
            let refs = self.refs.read(cx);
            (refs.hidden_sections().clone(), refs.linked_worktrees())
        };
        let available = self.available(cx);
        if section == SidebarSection::Worktrees {
            let shown = !effective_hidden(&set, linked).contains(&SidebarSection::Worktrees);
            if shown && !can_hide(section, &effective_hidden(&set, linked), &available) {
                return self.say(msg::sidebar::SECTIONS_LAST_ONE.get(), cx);
            }
            set_worktrees_shown(&mut set, linked, !shown);
        } else if !set.remove(&section) {
            if !can_hide(section, &effective_hidden(&set, linked), &available) {
                return self.say(msg::sidebar::SECTIONS_LAST_ONE.get(), cx);
            }
            set.insert(section);
        }
        if let Err(why) = self.apply_sections(set, cx) {
            self.say(why, cx);
        }
    }

    /// Shows WORKTREES even in a repository with no linked worktree, and puts the selection on it.
    fn show_worktrees(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (mut set, linked) = {
            let refs = self.refs.read(cx);
            (refs.hidden_sections().clone(), refs.linked_worktrees())
        };
        if effective_hidden(&set, linked).contains(&SidebarSection::Worktrees) {
            set_worktrees_shown(&mut set, linked, true);
            if let Err(why) = self.apply_sections(set, cx) {
                return self.say(why, cx);
            }
        }
        self.show_left = true;
        self.focus_section(SidebarSection::Worktrees, window, cx);
    }

    /// The checklist: one tick per section that exists here, at least one stays ticked.
    /// The rows of the sections checklist as the pane stands now.
    pub(in crate::app) fn sections_menu_items(
        &self,
        cx: &gpui_kit::App,
    ) -> Vec<crate::ref_menu::Item> {
        let (set, linked) = {
            let refs = self.refs.read(cx);
            (refs.hidden_sections().clone(), refs.linked_worktrees())
        };
        crate::ref_menu::sections_items(
            &effective_hidden(&set, linked),
            &self.available(cx),
            sidebar::is_global(cx),
        )
    }
}
