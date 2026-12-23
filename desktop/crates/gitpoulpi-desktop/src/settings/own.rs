//! The rows of the Settings pages that are not a plain config key: the list pages (Profiles, Open in,
//! Images), their rows and buttons, and the commands of a list (`preferences.list_*`).

use gitpoulpi_app::settings::lists::editors::{EditorButton, EditorField};
use gitpoulpi_app::settings::lists::{profiles, AddKind, ListOp};
use gitpoulpi_app::settings::{Action, Control, Target};
use gitpoulpi_i18n::msg::{list_editor as t, settings_screen as screen};
use gpui_kit::{Context, Window};

use super::edit::Edit;
use super::lists::{self, ListKind, Outcome};
use super::model::Item;
use super::view::SettingsView;
use crate::commands::picker::{self, PickRow, Provider};
use crate::commands::status::Notice;
use crate::dialogs::{self, Choice, Spec};
use crate::prefs::PrefsStore;

/// What a list command does to the selected item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListCmd {
    Add,
    Duplicate,
    Remove,
    MoveUp,
    MoveDown,
}

impl SettingsView {
    /// The kind of the list page that is shown.
    pub fn list_kind(&self) -> Option<ListKind> {
        ListKind::of(self.page).filter(|_| self.query.is_empty())
    }

    /// The list of the page that is shown.
    pub fn list_pane(&self) -> Option<&lists::ListPane> {
        let kind = self.list_kind()?;
        self.pages
            .iter()
            .find(|p| p.page == kind.page())
            .and_then(|p| p.list.as_ref())
            .map(|(pane, _)| pane)
    }

    /// Selects item `index` of the shown list.
    pub fn select_list_item(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(kind) = self.list_kind() else { return };
        let len = self.list_pane().map_or(0, |p| p.spec.items.len());
        if index >= len {
            return;
        }
        self.extras.selected.insert(kind, index);
        match kind {
            ListKind::Workflow => self.workflow_select(index, cx),
            ListKind::Sequences => self.sequence_select(index, cx),
            #[cfg(feature = "ai")]
            ListKind::Ai => self.ai_select(index, cx),
            _ => self.rebuild(cx),
        }
    }

    /// Builds the pages again from the files and the selections.
    pub(super) fn rebuild(&mut self, cx: &mut Context<Self>) {
        self.build_pages(cx);
        self.inputs_stale = true;
        let n = self.visible().len();
        self.selected = self.selected.min(n.saturating_sub(1));
        self.refresh_key_acl(cx);
        cx.notify();
    }

    /// The commands of a list: Insert, Ctrl+D, Delete, Alt+Up and Alt+Down, and the buttons under it.
    pub fn list_command(&mut self, cmd: ListCmd, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(kind), Some(pane)) = (self.list_kind(), self.list_pane().cloned()) else {
            return;
        };
        let at = pane.selected;
        let len = pane.spec.items.len();
        match cmd {
            ListCmd::Add => match &pane.spec.add {
                AddKind::Plain => self.run_op(kind, ListOp::Add(None), window, cx),
                AddKind::Menu(entries) => self.pick_add(kind, entries.clone(), window, cx),
            },
            ListCmd::Duplicate if pane.spec.duplicate && at < len => {
                self.run_op(kind, ListOp::Duplicate(at), window, cx)
            }
            ListCmd::Remove if len > pane.spec.min_len && at < len => {
                if pane.spec.items[at].pristine {
                    self.run_op(kind, ListOp::Remove(at), window, cx);
                } else {
                    self.ask_remove(kind, at, pane.spec.items[at].label.clone(), window, cx);
                }
            }
            ListCmd::MoveUp if pane.spec.reorder && at > 0 => self.run_op(
                kind,
                ListOp::Move {
                    from: at,
                    to: at - 1,
                },
                window,
                cx,
            ),
            ListCmd::MoveDown if pane.spec.reorder && at + 1 < len => self.run_op(
                kind,
                ListOp::Move {
                    from: at,
                    to: at + 1,
                },
                window,
                cx,
            ),
            _ => {}
        }
    }

    /// A list command from a key: Delete on the Keybindings page resets the shortcut instead.
    pub fn list_or_binding(&mut self, cmd: ListCmd, window: &mut Window, cx: &mut Context<Self>) {
        if cmd == ListCmd::Remove && self.list_kind().is_none() {
            self.reset_selected_binding(window, cx);
            return;
        }
        self.list_command(cmd, window, cx);
    }

    /// Whether a list command can run now (the buttons dim when it cannot).
    pub fn list_can(&self, cmd: ListCmd) -> bool {
        let Some(pane) = self.list_pane() else {
            return false;
        };
        let (at, len) = (pane.selected, pane.spec.items.len());
        match cmd {
            ListCmd::Add => true,
            ListCmd::Duplicate => pane.spec.duplicate && at < len,
            ListCmd::Remove => len > pane.spec.min_len && at < len,
            ListCmd::MoveUp => pane.spec.reorder && at > 0 && at < len,
            ListCmd::MoveDown => pane.spec.reorder && at + 1 < len,
        }
    }

    /// Applies one gesture to the shown list (the buttons, the keys and the tests all end here).
    pub fn list_op(&mut self, op: ListOp, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(kind) = self.list_kind() {
            self.run_op(kind, op, window, cx);
        }
    }

    /// Moves item `from` to `to` (a drag, or the move buttons).
    pub fn move_list_item(
        &mut self,
        from: usize,
        to: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(kind) = self.list_kind() {
            self.run_op(kind, ListOp::Move { from, to }, window, cx);
        }
    }

    fn pick_add(
        &mut self,
        kind: ListKind,
        entries: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let me = cx.entity().downgrade();
        let rows: Vec<PickRow> = entries
            .into_iter()
            .enumerate()
            .map(|(i, label)| {
                let me = me.clone();
                let mut row = crate::commands::palette::pick(label, String::new(), |_| {});
                row.run = std::rc::Rc::new(move |window, cx| {
                    let _ = me.update(cx, |v, cx| v.run_op(kind, ListOp::Add(Some(i)), window, cx));
                });
                row
            })
            .collect();
        let provider: Provider = std::rc::Rc::new(move |query, _| {
            crate::commands::palette::filtered(rows.clone(), query)
        });
        let title = t::ADD.get().to_string();
        picker::open(
            window,
            cx,
            crate::commands::palette::simple_texts(&title, screen::SEARCH_PLACEHOLDER.get()),
            provider,
        );
    }

    fn ask_remove(
        &mut self,
        kind: ListKind,
        at: usize,
        label: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let spec = Spec {
            title: t::REMOVE_TITLE.get().to_string(),
            lines: vec![t::remove_prompt(label)],
            choices: vec![
                Choice::new(t::CANCEL.get()),
                Choice::destructive(t::REMOVE.get()),
            ],
            hint: gitpoulpi_i18n::msg::diff_actions::CONFIRM_HINT
                .get()
                .to_string(),
            highlight_first: true,
            yes_no_keys: false,
        };
        let me = cx.entity().downgrade();
        dialogs::open(
            window,
            cx,
            spec,
            move |answer, cx| {
                if answer == 1 {
                    // The dialog is gone; the view takes the answer on its next turn.
                    let _ = me.update(cx, |v, cx| v.remove_confirmed(kind, at, cx));
                }
            },
            || {},
        );
    }

    fn remove_confirmed(&mut self, kind: ListKind, at: usize, cx: &mut Context<Self>) {
        let result = self.apply_list_op(kind, &ListOp::Remove(at), cx);
        self.finished_with(result, cx);
    }

    fn run_op(&mut self, kind: ListKind, op: ListOp, window: &mut Window, cx: &mut Context<Self>) {
        if kind == ListKind::Sequences && self.in_steps() && matches!(op, ListOp::Add(None)) {
            self.pick_step(window, cx);
            return;
        }
        let result = self.apply_list_op(kind, &op, cx);
        self.finished_with(result, cx);
    }

    fn apply_list_op(
        &mut self,
        kind: ListKind,
        op: &ListOp,
        cx: &mut Context<Self>,
    ) -> Result<Option<&'static str>, String> {
        let Some(pane) = self.list_pane().cloned() else {
            return Ok(None);
        };
        match kind {
            ListKind::Workflow => return self.workflow_op(op, cx),
            ListKind::Sequences => return self.sequence_op(op, cx),
            #[cfg(feature = "ai")]
            ListKind::Ai => return self.ai_op(op, cx),
            _ => {}
        }
        let config = PrefsStore::get(cx).common().clone();
        match lists::apply_op(kind, &config, &pane, op) {
            Some(out) => self.write_outcome(kind, out, cx).map(Some),
            None => Ok(None),
        }
    }

    /// Writes what a list edit wants: the whole array, then the single keys; the selection follows.
    fn write_outcome(
        &mut self,
        kind: ListKind,
        out: Outcome,
        cx: &mut Context<Self>,
    ) -> Result<&'static str, String> {
        PrefsStore::write_config_file(cx, |path| out.write.run(path))?;
        for (key, value) in &out.keys {
            PrefsStore::set_setting(cx, key, value)?;
        }
        self.extras.selected.insert(kind, out.selected);
        self.rebuild(cx);
        Ok(match kind.editors() {
            Some(page) => page.saved_text(),
            None => screen::PROFILES_SAVED.get(),
        })
    }

    fn finished_with(
        &mut self,
        result: Result<Option<&'static str>, String>,
        cx: &mut Context<Self>,
    ) {
        self.message = match result {
            Ok(Some(text)) => Some(Notice::info(text)),
            Ok(None) => None,
            Err(why) => Some(Notice::error(why)),
        };
        cx.notify();
    }

    /// An edit of a row that is not a plain config key. `None`: it is not one of these rows.
    pub(super) fn edit_own(
        &mut self,
        item: &Item,
        edit: &Edit,
        cx: &mut Context<Self>,
    ) -> Option<Result<(), String>> {
        let config = PrefsStore::get(cx).common().clone();
        let kind = ListKind::of(self.page);
        let sel = kind
            .and_then(|k| self.extras.selected.get(&k).copied())
            .unwrap_or(0);
        let result = match (item.row.target, edit) {
            #[cfg(feature = "ai")]
            (Target::Global("ai.default_profile"), Edit::Index(i)) => {
                let id = gitpoulpi_app::settings::lists::ai_profiles::default_profile_for_choice(
                    &config.ai, *i,
                );
                return Some(PrefsStore::set_setting(cx, "ai.default_profile", &id));
            }
            (Target::Global("general.active_profile"), Edit::Index(i)) => {
                let id = profiles::active_id_for_choice(&config.profiles, *i);
                return Some(PrefsStore::set_setting(cx, "general.active_profile", &id));
            }
            (
                Target::Profile(..) | Target::Editor(_, EditorField::Label | EditorField::Command),
                Edit::Text(text),
            ) => lists::commit_text(&config, item.row.target, sel, text)
                .map(|o| o.map(|o| (kind, o))),
            (Target::Editor(_, EditorField::Worktree), Edit::Toggle(on)) => {
                Ok(lists::set_worktree(&config, sel, *on).map(|o| (kind, o)))
            }
            (Target::Editor(page, EditorField::Chips), Edit::Chip(n)) => {
                Ok(lists::insert_variable(page, &config, sel, *n).map(|o| (kind, o)))
            }
            _ => return None,
        };
        Some(match result {
            Err(why) => Err(why),
            Ok(None) => Ok(()),
            Ok(Some((Some(kind), out))) => self.write_outcome(kind, out, cx).map(|_| ()),
            Ok(Some((None, _))) => Ok(()),
        })
    }

    /// Puts the keyboard cursor on the list line of the page.
    pub fn focus_list_line(&mut self, cx: &mut Context<Self>) {
        self.go_zone(super::view::Zone::List, cx);
    }

    /// Presses button `j` of the row that writes `key` (the keyboard and the tests).
    pub fn press_key(&mut self, key: &str, j: usize, window: &mut Window, cx: &mut Context<Self>) {
        let action = self
            .item_of(key)
            .and_then(|(p, i)| self.item(p, i))
            .and_then(|it| match &it.row.control {
                Control::Buttons(b) => b.get(j).map(|b| b.action),
                _ => None,
            });
        match action {
            Some(action) if font_act(action).is_some() => self.press_action(action, window, cx),
            Some(Action::Host(name)) => {
                if !self.press_host(name, window, cx)
                    && !self.integration_press_key(key, name, window, cx)
                {
                    #[cfg(feature = "ai")]
                    self.press_ai_general(name, window, cx);
                }
            }
            Some(action) => self.press_action(action, window, cx),
            None => {}
        }
    }

    /// A button of a row: the one thing a press does, wherever the row is from.
    pub fn press_action(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(act) = font_act(action) {
            // It rebuilds these pages: after this update.
            window.defer(cx, move |window, cx| {
                crate::cjk_font::ui::run(act, window, cx)
            });
        } else if let Action::Workflow(button) = action {
            self.press_workflow(button, cx);
        } else if let Action::Sequence(button) = action {
            self.press_sequence(button, window, cx);
        } else if let Action::GitBackend(button) = action {
            let result = super::git_backend_page::press(button, cx);
            self.rebuild(cx);
            self.message = Some(match result {
                Ok(text) => Notice::info(text),
                Err(why) => Notice::error(why),
            });
            cx.notify();
        } else if let Action::RepoAuth(button) = action {
            self.press_repo_auth(button, window, cx);
        } else if let Action::Host(name) = action {
            if !self.press_host(name, window, cx) {
                #[cfg(feature = "ai")]
                self.press_ai_general(name, window, cx);
            }
        } else if matches!(action, Action::GenerateSshKey | Action::ForgetCredentials) {
            self.press_ssh(action, window, cx);
        } else if matches!(action, Action::Ai(_)) {
            #[cfg(feature = "ai")]
            if let Action::Ai(button) = action {
                self.press_ai(button, window, cx);
            }
        } else if !self.press(action, window, cx) {
            self.press_repo(action, window, cx);
        }
    }

    /// A button of a row (`Restore`, `Test`...). `true` when it was one of this module's.
    pub fn press(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Action::Editor(page, button) = action else {
            return false;
        };
        match button {
            EditorButton::Restore => {
                let kind = if page == gitpoulpi_app::settings::lists::editors::EditorsPage::OpenIn {
                    ListKind::OpenIn
                } else {
                    ListKind::Images
                };
                let result = self.write_outcome(kind, lists::restore(page), cx).map(Some);
                self.finished_with(result, cx);
            }
            EditorButton::Test => self.test_entry(page, window, cx),
        }
        true
    }

    /// "Test on current tab": runs the selected entry on the folder of the active tab.
    fn test_entry(
        &mut self,
        page: gitpoulpi_app::settings::lists::editors::EditorsPage,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use gitpoulpi_app::settings::lists::editors::EditorsPage;
        use gitpoulpi_i18n::msg::{settings_images as images_t, settings_open_in as open_t};
        let config = PrefsStore::get(cx).common().clone();
        let list = lists::editor_list(page, &config);
        let kind = if page == EditorsPage::OpenIn {
            ListKind::OpenIn
        } else {
            ListKind::Images
        };
        let at = self.extras.selected.get(&kind).copied().unwrap_or(0);
        let Some(entry) = list.get(at.min(list.len().saturating_sub(1))).cloned() else {
            return;
        };
        if page == EditorsPage::Images {
            // The editor opens a read-only copy of a sample picture, never a file of a repository.
            let notice = match gitpoulpi_link::image_editor::materialise(
                gitpoulpi_link::image_editor::SAMPLE_PNG,
                "settings-test",
                gitpoulpi_link::image_editor::SAMPLE_NAME,
            ) {
                Err(why) => Notice::error(open_t::test_failed(&entry.label, why)),
                Ok(sample) => match gitpoulpi_link::image_editor::run_with(
                    &list,
                    at.min(list.len().saturating_sub(1)),
                    &sample,
                    &|_| gitpoulpi_link::open_in::RepoInfo::default(),
                    &|run| crate::commands::file_ops::spawn(&run.argv, Some(&run.dir)),
                ) {
                    Ok(_) => Notice::info(images_t::tested(&entry.label)),
                    Err(why) => Notice::error(open_t::test_failed(&entry.label, why)),
                },
            };
            self.say(notice, cx);
            return;
        }
        let folder = super::active_root(cx);
        let Some(folder) = folder else {
            self.say(Notice::error(screen::NONE.get()), cx);
            return;
        };
        let notice = match crate::commands::file_ops::run_open_in(
            crate::prefs::PrefsStore::get(cx).common(),
            &entry,
            &folder,
        ) {
            Ok(_) => Notice::info(open_t::tested(&entry.label)),
            Err(why) => Notice::error(open_t::test_failed(&entry.label, why)),
        };
        self.say(notice, cx);
    }
}

/// What `action` does to the downloaded font, when it is one of its buttons.
fn font_act(action: Action) -> Option<crate::cjk_font::ui::Act> {
    match action {
        Action::Host(name) => crate::cjk_font::ui::act_of_button(name),
        _ => None,
    }
}

/// Whether the control of `item` is a button row (Enter presses its first button).
pub fn first_button(item: &Item) -> Option<Action> {
    match &item.row.control {
        Control::Buttons(buttons) => buttons.iter().find(|b| b.enabled).map(|b| b.action),
        _ => None,
    }
}
