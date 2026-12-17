//! The Workflow page (Settings > Repository > Workflow): the branching workflow of the active
//! repository, edited as a draft over the shared `gitpoulpi_app::settings::workflow`. Nothing is
//! written until a Save button is pressed: "Save to the shared workflow file" writes the draft to it
//! and drops this user's override, "Only for me" writes the difference into the repository's own state
//! file. The draft lives in [`WfState`], shared by the view's rebuilds.

use std::cell::RefCell;
use std::rc::Rc;

use gitpoulpi_app::settings::lists::ListOp;
use gitpoulpi_app::settings::workflow::{
    self as shared, ButtonOutcome, HookEdit, WfButton, WfCtx, WfTarget, WorkflowDraft,
};
use gitpoulpi_app::settings::{Control, Row, Target};
use gitpoulpi_config::Config;
use gitpoulpi_core::workflow::Imported;
use gitpoulpi_i18n::msg::settings_workflow as t;
use gitpoulpi_session::RepoState;
use gpui_kit::{Context, Window};

use super::edit::Edit;
use super::lists::{Built, ListKind, ListPane};
use super::model::{Extras, Item};
use super::view::SettingsView;
use crate::commands::status::Notice;
use crate::form_dialog::{self, Field, FormSpec};
use crate::prefs::PrefsStore;

/// The draft of the page and what it previews against.
#[derive(Clone, Default)]
pub struct WfState {
    draft: Rc<RefCell<WorkflowDraft>>,
    /// The local branch names of the repository (the daemon answers), for the previews.
    pub branches: Vec<String>,
    /// What the repository's own tooling configuration offers to import (nothing yet on the desktop).
    pub imports: Vec<Imported>,
}

impl std::fmt::Debug for WfState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WfState")
            .field("branches", &self.branches)
            .finish_non_exhaustive()
    }
}

impl WfState {
    /// Forgets the draft: the next use reads the files again.
    pub fn reload(&self) {
        self.draft.borrow_mut().reload();
    }
}

fn ctx<'a>(
    snap: &'a super::repo_pages::RepoSnapshot,
    config: &'a Config,
    state: &'a WfState,
) -> WfCtx<'a> {
    WfCtx {
        repo_root: &snap.root,
        state_dir: &config.session.per_repo_state_dir,
        branches: &state.branches,
        imports: &state.imports,
    }
}

/// The page for the repository of the active tab: its general rows, the list and the selected
/// item's rows. `None` without a repository (the page is not listed then).
pub fn build(extras: &Extras, config: &Config) -> Option<Built> {
    let snap = extras.repo.as_ref()?;
    let state = &extras.workflow;
    let cx = ctx(snap, config, state);
    let mut draft = state.draft.borrow_mut();
    draft.normalise(&cx);
    Some(Built {
        general: draft
            .general_rows(&cx)
            .into_iter()
            .map(without_hooks_line)
            .collect(),
        pane: ListPane {
            kind: ListKind::Workflow,
            spec: draft.list_spec(&cx),
            selected: draft.list_selected(&cx),
            presets: Vec::new(),
        },
        detail: draft.item_rows(&cx),
    })
}

/// The line under the Hooks heading stays blank, as the terminal UI draws that page (its text is said by the
/// hook editor, which shows it while editing).
fn without_hooks_line(mut row: Row) -> Row {
    if row.label.is_empty()
        && matches!(&row.control, Control::Info(text) if text == t::HOOKS_WARNING.get())
    {
        row.control = Control::Info(String::new());
    }
    row
}

impl SettingsView {
    /// The Workflow draft was edited and not saved (the close guard asks before it is dropped).
    pub fn workflow_dirty(&self, cx: &gpui_kit::App) -> bool {
        let Some(snap) = self.extras.repo.as_ref() else {
            return false;
        };
        let state = &self.extras.workflow;
        let config = PrefsStore::get(cx).common();
        let wcx = ctx(snap, config, state);
        let draft = state.draft.borrow();
        draft.is_loaded() && draft.dirty(&wcx)
    }

    /// Drops the unsaved draft: the next use reads the files again.
    pub fn drop_workflow_draft(&mut self) {
        self.extras.workflow.reload();
    }

    /// Reads the branch names for the previews from the daemon of the active tab.
    pub(super) fn ask_workflow_branches(&mut self, cx: &mut Context<Self>) {
        let Some(ws) = crate::app::workspace_of(cx) else {
            return;
        };
        let refs = ws.read(cx).backend().refs();
        cx.spawn(async move |this, cx| {
            let Ok(refs) = refs.await else { return };
            let names = shared::branch_names(refs.iter().filter_map(|r| match &r.kind {
                gitpoulpi_core::domain::RefKind::LocalBranch { name } => Some(name.as_str()),
                _ => None,
            }));
            let _ = this.update(cx, |this, cx| {
                this.extras.workflow.branches = names;
                this.rebuild(cx);
            });
        })
        .detach();
    }

    fn with_draft<R>(
        &mut self,
        cx: &Context<Self>,
        f: impl FnOnce(&mut WorkflowDraft, &WfCtx) -> R,
    ) -> Option<R> {
        let config = PrefsStore::get(cx).common().clone();
        let snap = self.extras.repo.as_ref()?;
        let state = &self.extras.workflow;
        let wcx = ctx(snap, &config, state);
        let mut draft = state.draft.borrow_mut();
        Some(f(&mut draft, &wcx))
    }

    /// The selection moved to list item `index`.
    pub(super) fn workflow_select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.with_draft(cx, |d, c| d.select_index(c, index));
        self.rebuild(cx);
    }

    /// A list gesture on the draft.
    pub(super) fn workflow_op(
        &mut self,
        op: &ListOp,
        cx: &mut Context<Self>,
    ) -> Result<Option<&'static str>, String> {
        let result = self
            .with_draft(cx, |d, c| d.list_op(c, op))
            .unwrap_or(Ok(()));
        self.rebuild(cx);
        result.map(|()| None)
    }

    /// An edit of a row of the page.
    pub(super) fn edit_workflow(
        &mut self,
        target: WfTarget,
        item: &Item,
        edit: &Edit,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let control = item.row.control.clone();
        let result = self
            .with_draft(cx, |d, c| match (&control, edit) {
                (_, Edit::Toggle(on)) => {
                    d.commit_bool(c, target, *on);
                    Ok(())
                }
                (Control::Combo { .. }, Edit::Text(v)) => {
                    d.commit_combo(c, target, v);
                    Ok(())
                }
                (Control::Area(_), Edit::Text(v)) => {
                    d.apply_hook_edit(
                        c,
                        &HookEdit {
                            target,
                            text: v.clone(),
                        },
                    );
                    Ok(())
                }
                (_, Edit::Text(v)) => d.commit_text(c, target, v),
                _ => Ok(()),
            })
            .unwrap_or(Ok(()));
        self.rebuild(cx);
        result
    }

    /// The multi-line editor of a hook row: Ctrl+S (or Save) applies it to the draft.
    pub fn open_hook_editor(
        &mut self,
        target: WfTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(Some(edit)) = self.with_draft(cx, |d, c| HookEdit::open(d.draft(c), target))
        else {
            return;
        };
        let me = cx.entity().downgrade();
        let spec = FormSpec {
            title: edit.title().to_string(),
            intro: vec![t::HOOKS_WARNING.get().to_string()],
            fields: vec![Field::area("", "", &edit.text)],
            submit: t::EDITOR_SAVE.get().to_string(),
            cancel: gitpoulpi_i18n::msg::dialog::CANCEL.get().to_string(),
        };
        form_dialog::open(
            window,
            cx,
            spec,
            |_| Ok(()),
            move |values, _, cx| {
                let text = values.text(0).to_string();
                let _ = me.update(cx, |v, cx| {
                    let row =
                        Row::plain("", Control::Area(String::new()), Target::Workflow(target));
                    let key = super::model::own_key(&row);
                    if let Some(item) = v.item_of(&key).and_then(|(p, i)| v.item(p, i)).cloned() {
                        let r = v.edit_workflow(target, &item, &Edit::Text(text), cx);
                        v.finished(r, cx);
                    }
                });
            },
        );
    }

    /// A button of the page.
    pub(super) fn press_workflow(&mut self, button: WfButton, cx: &mut Context<Self>) {
        let outcome = self
            .with_draft(cx, |d, c| d.button(c, button))
            .unwrap_or(ButtonOutcome::Done);
        match outcome {
            ButtonOutcome::Done => {}
            ButtonOutcome::SaveShared => self.workflow_save_shared(cx),
            ButtonOutcome::SaveMine => self.workflow_save_mine(cx),
        }
        self.rebuild(cx);
    }

    fn workflow_save_shared(&mut self, cx: &mut Context<Self>) {
        match self.with_draft(cx, |d, c| d.save_shared(c)) {
            Some(Ok(said)) => {
                // The shared file now holds the draft, this user's layer included: it is dropped so it
                // cannot shadow a teammate's later edit of the file.
                let dropped = self.set_workflow_override(None);
                self.extras.workflow.reload();
                cx.defer(crate::flow::reload);
                match dropped {
                    Ok(()) => self.say(Notice::info(said), cx),
                    Err(why) => self.say(Notice::error(why), cx),
                }
            }
            Some(Err(why)) => self.say(Notice::error(why), cx),
            None => {}
        }
    }

    fn workflow_save_mine(&mut self, cx: &mut Context<Self>) {
        let Some(ovr) = self.with_draft(cx, |d, c| d.mine_override(c)) else {
            return;
        };
        match self.set_workflow_override(ovr) {
            Ok(()) => {
                self.extras.workflow.reload();
                cx.defer(crate::flow::reload);
                self.say(Notice::info(WorkflowDraft::saved_mine_text()), cx);
            }
            Err(why) => self.say(Notice::error(why), cx),
        }
    }

    /// Writes this user's override into the repository state (`None` drops it), starting from what is
    /// on disk so nothing else in the file is lost.
    fn set_workflow_override(
        &mut self,
        ovr: Option<gitpoulpi_core::workflow::WorkflowOverride>,
    ) -> Result<(), String> {
        let Some(snap) = self.extras.repo.as_ref() else {
            return Ok(());
        };
        let mut state = RepoState::load(&snap.state_path).unwrap_or_default();
        if state.workflow == ovr {
            return Ok(());
        }
        state.workflow = ovr;
        state
            .save(&snap.state_path)
            .map_err(gitpoulpi_i18n::msg::settings_screen::repo_settings_error)
    }
}

/// The hook target of `item` when it is one of the hook rows (multi-line: they open an editor).
pub fn hook_target(item: &Item) -> Option<WfTarget> {
    match item.row.target {
        Target::Workflow(t @ (WfTarget::HookAfterStart | WfTarget::HookBeforeFinish)) => Some(t),
        _ => None,
    }
}
