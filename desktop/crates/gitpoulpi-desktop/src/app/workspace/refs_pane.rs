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
use crate::app::actions::with_workspace;
use crate::commands::refs_pane_ops::RefsPaneOp;
use crate::daemon::refs_ops::drop_is_valid;
use crate::form_dialog::{self, Field, FormSpec};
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
            RefsPaneOp::SectionsMenu => self.sections_form(window, cx),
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

    fn mark_drop(&mut self, cx: &mut Context<Self>) {
        let Some(selected) = self.refs.read(cx).selected_target() else {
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
        let Some(target) = self.refs.read(cx).selected_target() else {
            return self.say(msg::input::SELECT_REF_REFS.get(), cx);
        };
        if !drop_is_valid(&source, &target) {
            let text = if source == target {
                msg::input::nothing_to_do(source.name(), target.name())
            } else {
                msg::input::drop_marked_refused(target.name(), source.name())
            };
            return self.say(text, cx);
        }
        let at = self.menu_origin(cx);
        self.open_drop_menu(source, target, at, window, cx);
        if self.ref_menu().is_some() {
            self.repo.ref_mark = None;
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
    fn sections_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (set, linked) = {
            let refs = self.refs.read(cx);
            (refs.hidden_sections().clone(), refs.linked_worktrees())
        };
        let available = self.available(cx);
        let hidden = effective_hidden(&set, linked);
        let spec = FormSpec {
            title: msg::sidebar::SECTIONS_MENU_TITLE.get().to_string(),
            intro: Vec::new(),
            fields: available
                .iter()
                .map(|s| Field::check(s.display_title(), !hidden.contains(s)))
                .collect(),
            submit: msg::remotes::FORM_SAVE.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        let sections = available.clone();
        let check = move |v: &form_dialog::Values| {
            if (0..sections.len()).any(|i| v.check(i)) {
                Ok(())
            } else {
                Err(msg::sidebar::SECTIONS_LAST_ONE.get().to_string())
            }
        };
        form_dialog::open(window, cx, spec, check, move |v, _, cx| {
            with_workspace(cx, move |ws, _, cx| {
                let (mut set, linked) = {
                    let refs = ws.refs.read(cx);
                    (refs.hidden_sections().clone(), refs.linked_worktrees())
                };
                for (i, section) in available.iter().enumerate() {
                    let shown = !effective_hidden(&set, linked).contains(section);
                    if shown == v.check(i) {
                        continue;
                    }
                    if *section == SidebarSection::Worktrees {
                        set_worktrees_shown(&mut set, linked, v.check(i));
                    } else if v.check(i) {
                        set.remove(section);
                    } else {
                        set.insert(*section);
                    }
                }
                if let Err(why) = ws.apply_sections(set, cx) {
                    ws.say(why, cx);
                }
            });
        });
    }
}
