//! The Workflow page's draft: the workflow being edited, its selection, the
//! commits of its rows and the save outcomes.
//!
//! The page edits a **draft** (the effective workflow: the shared file with
//! this user's override on top) and writes nothing until a Save button is
//! used. A frontend owns one [`WorkflowDraft`], fills a [`WfCtx`] for each
//! call, draws [`WorkflowDraft::general_rows`] / [`WorkflowDraft::item_rows`],
//! feeds every edit to `commit_*` and every button to [`WorkflowDraft::button`],
//! and performs the writes [`WorkflowDraft::save_shared`] and
//! [`WorkflowDraft::mine_override`] describe.

use super::values::{finish_mode_of, issue_mode_of, override_from, parse_list, strategy_of};
use super::{apply_op, list_spec, Selection, WfButton, WfKind, WfTarget};
use crate::settings::lists::{ListOp, ListSpec};
use gitpoulpi_core::workflow::{
    detect, Detection, Hooks, Imported, IssueFlow, Workflow, WorkflowOverride, WorkflowTemplate,
};
use gitpoulpi_i18n::msg::settings_workflow as t;
use gitpoulpi_session::{save_shared, workflow_path_for, LoadedWorkflow};
use std::cell::OnceCell;
use std::path::{Path, PathBuf};

/// What the draft needs from the frontend on each call.
#[derive(Debug, Clone, Copy)]
pub struct WfCtx<'a> {
    /// The repository's folder.
    pub repo_root: &'a Path,
    /// `session.per_repo_state_dir` (where `workflow.toml` lives).
    pub state_dir: &'a str,
    /// The branch names the page previews against, from [`branch_names`].
    pub branches: &'a [String],
    /// What the window's report found to import (a Git-flow config, ...).
    pub imports: &'a [Imported],
}

/// The branch names the page previews against: sorted, no duplicates.
pub fn branch_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut names: Vec<String> = names.into_iter().map(str::to_string).collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// The shared workflow file of a repository.
pub fn shared_path(repo_root: &Path, state_dir: &str) -> PathBuf {
    workflow_path_for(repo_root, state_dir)
}

/// What a [`WorkflowDraft::button`] press leaves to the frontend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonOutcome {
    /// Handled: the draft or the notice changed.
    Done,
    /// Write the draft to the shared file ([`WorkflowDraft::save_shared`]).
    SaveShared,
    /// Write this user's override ([`WorkflowDraft::mine_override`]).
    SaveMine,
}

/// The workflow being edited. The files are read on first use.
#[derive(Default)]
pub struct WorkflowDraft {
    /// The workflow being edited; read from the files on first use.
    draft: OnceCell<Workflow>,
    /// The shared file's workflow (none when the file does not exist yet).
    shared: OnceCell<Option<Workflow>>,
    /// The draft as loaded: the page is dirty when the draft differs.
    baseline: OnceCell<Workflow>,
    /// What the master list points at.
    pub sel: Selection,
    pub(super) detections: Option<Vec<Detection>>,
    /// What the last action said (detect, discard...), shown on the page.
    pub(super) notice: Option<String>,
}

impl WorkflowDraft {
    fn load(cx: &WfCtx) -> (Workflow, Option<Workflow>) {
        match LoadedWorkflow::load(cx.repo_root, cx.state_dir) {
            Ok(loaded) => {
                let shared = loaded.shared.as_ref().map(|s| s.workflow.clone());
                (loaded.effective(), shared)
            }
            Err(_) => (Workflow::default(), None),
        }
    }

    /// The draft, read from the files on first use.
    pub fn draft(&self, cx: &WfCtx) -> &Workflow {
        self.draft.get_or_init(|| {
            let (draft, shared) = Self::load(cx);
            let _ = self.shared.set(shared);
            let _ = self.baseline.set(draft.clone());
            draft
        })
    }

    fn shared(&self, cx: &WfCtx) -> Option<&Workflow> {
        self.draft(cx);
        self.shared.get().and_then(|s| s.as_ref())
    }

    fn draft_mut(&mut self, cx: &WfCtx) -> &mut Workflow {
        self.draft(cx);
        self.draft.get_mut().expect("initialised above")
    }

    /// Whether the page was ever opened (the draft is read on first use).
    pub fn is_loaded(&self) -> bool {
        self.draft.get().is_some()
    }

    /// Whether the draft differs from what was loaded.
    pub fn dirty(&self, cx: &WfCtx) -> bool {
        let draft = self.draft(cx);
        self.baseline.get().is_some_and(|b| b != draft)
    }

    /// Forgets the draft: the next use reads the files again.
    pub fn reload(&mut self) {
        self.draft = OnceCell::new();
        self.shared = OnceCell::new();
        self.baseline = OnceCell::new();
        self.sel = Selection::default();
        self.detections = None;
    }

    /// The text of the last action, when the page shows one.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// Any edit clears the last action's text.
    pub fn touch(&mut self) {
        self.notice = None;
    }

    fn select_general(&mut self) {
        self.sel.kind = WfKind::General;
        self.sel.base = 0;
        self.sel.topic = 0;
    }

    // -- the list ---------------------------------------------------------

    /// The selected kind, falling back to the first rule when what the
    /// indexes point at is gone (removed, or the draft was replaced).
    pub fn kind(&self, cx: &WfCtx) -> WfKind {
        self.sel.kind(self.draft(cx))
    }

    /// Replaces a selection that points at nothing by the first rule (the
    /// list has no General row: that is the other tab).
    pub fn normalise(&mut self, cx: &WfCtx) {
        self.sel = self.sel.normalised(self.draft(cx));
    }

    /// The list index of the current selection.
    pub fn list_selected(&self, cx: &WfCtx) -> usize {
        self.sel.list_index(self.draft(cx))
    }

    /// Selects the list item `i`.
    pub fn select_index(&mut self, cx: &WfCtx, i: usize) {
        self.sel = self.sel.select(self.draft(cx), i);
    }

    /// The master list: the bases, the topic types, and the finish rules of
    /// the topic type in play, each group under its header.
    pub fn list_spec(&self, cx: &WfCtx) -> ListSpec {
        list_spec(self.draft(cx), &self.sel)
    }

    /// One list operation on the draft (nothing is written: Save does that).
    /// `Err` is the refusal's text.
    pub fn list_op(&mut self, cx: &WfCtx, op: &ListOp) -> Result<(), String> {
        self.touch();
        let sel = self.sel;
        match apply_op(self.draft_mut(cx), sel, op) {
            Ok(Some(next)) => self.sel = next,
            Ok(None) => {}
            Err(refusal) => return Err(refusal.text().to_string()),
        }
        Ok(())
    }

    // -- committing -------------------------------------------------------

    /// A toggle row.
    pub fn commit_bool(&mut self, cx: &WfCtx, target: WfTarget, on: bool) {
        self.touch();
        let (bi, ti) = (self.sel.base, self.sel.topic);
        let wf = self.draft_mut(cx);
        match target {
            WfTarget::BaseProtected => {
                if let Some(b) = wf.bases.get_mut(bi) {
                    b.protected = on;
                }
            }
            WfTarget::BaseTag => {
                if let Some(b) = wf.bases.get_mut(bi) {
                    b.tag_on_merge = on;
                }
            }
            WfTarget::BaseEnvironment => {
                if let Some(b) = wf.bases.get_mut(bi) {
                    b.environment = on;
                }
            }
            WfTarget::TopicDelete => {
                if let Some(tp) = wf.topics.get_mut(ti) {
                    tp.delete_after_finish = on;
                }
            }
            _ => {}
        }
    }

    /// A combobox row.
    pub fn commit_combo(&mut self, cx: &WfCtx, target: WfTarget, value: &str) {
        self.touch();
        let (bi, ti, fi) = (self.sel.base, self.sel.topic, self.sel.finish);
        let value = value.trim().to_string();
        let opt = |v: &str| (!v.is_empty()).then(|| v.to_string());
        if target == WfTarget::Template {
            if let Some(template) = WorkflowTemplate::from_id(&value) {
                // A preset replaces the definition (nothing is saved yet);
                // the hooks and the issue flow are the user's own and stay.
                let preset = template.workflow();
                let wf = self.draft_mut(cx);
                wf.template = template;
                wf.bases = preset.bases;
                wf.topics = preset.topics;
                self.sel.base = 0;
                self.sel.topic = 0;
                self.sel.finish = 0;
            }
            return;
        }
        let wf = self.draft_mut(cx);
        match target {
            WfTarget::BaseParent => {
                if let Some(b) = wf.bases.get_mut(bi) {
                    b.parent = opt(&value);
                }
            }
            WfTarget::BaseMerge => {
                if let Some(b) = wf.bases.get_mut(bi) {
                    b.merge = strategy_of(&value);
                }
            }
            WfTarget::TopicParent => {
                if let Some(tp) = wf.topics.get_mut(ti) {
                    tp.parent = opt(&value);
                }
            }
            WfTarget::FinishInto => {
                if let Some(x) = wf.topics.get_mut(ti).and_then(|tp| tp.finish.get_mut(fi)) {
                    x.into = value;
                }
            }
            WfTarget::FinishMerge => {
                if let Some(x) = wf.topics.get_mut(ti).and_then(|tp| tp.finish.get_mut(fi)) {
                    x.merge = strategy_of(&value);
                }
            }
            WfTarget::TopicFinishMode => {
                if let Some(tp) = wf.topics.get_mut(ti) {
                    tp.finish_mode = finish_mode_of(&value);
                }
            }
            WfTarget::IssueMode => {
                wf.issue_flow.get_or_insert_with(IssueFlow::default).mode = issue_mode_of(&value);
            }
            _ => {}
        }
    }

    /// A typed value. `Err` is the refusal's text.
    pub fn commit_text(&mut self, cx: &WfCtx, target: WfTarget, draft: &str) -> Result<(), String> {
        self.touch();
        let value = draft.trim().to_string();
        let (bi, ti, fi) = (self.sel.base, self.sel.topic, self.sel.finish);
        let opt = |v: &str| (!v.is_empty()).then(|| v.to_string());
        match target {
            WfTarget::BaseName => {
                if value.is_empty() {
                    return Err(t::NAME_EMPTY.get().into());
                }
                let wf = self.draft_mut(cx);
                if wf
                    .bases
                    .iter()
                    .enumerate()
                    .any(|(i, b)| i != bi && b.name == value)
                {
                    return Err(t::name_taken(&value));
                }
                let Some(old) = wf.bases.get(bi).map(|b| b.name.clone()) else {
                    return Ok(());
                };
                wf.bases[bi].name = value.clone();
                // Parents and finish targets follow the rename.
                for b in &mut wf.bases {
                    if b.parent.as_deref() == Some(old.as_str()) {
                        b.parent = Some(value.clone());
                    }
                }
                for tp in &mut wf.topics {
                    if tp.parent.as_deref() == Some(old.as_str()) {
                        tp.parent = Some(value.clone());
                    }
                    for x in &mut tp.finish {
                        if x.into == old {
                            x.into = value.clone();
                        }
                    }
                }
            }
            WfTarget::BaseAliases => {
                if let Some(b) = self.draft_mut(cx).bases.get_mut(bi) {
                    b.names = parse_list(&value);
                }
            }
            WfTarget::TopicId => {
                if value.is_empty() {
                    return Err(t::ID_EMPTY.get().into());
                }
                let wf = self.draft_mut(cx);
                if wf
                    .topics
                    .iter()
                    .enumerate()
                    .any(|(i, tp)| i != ti && tp.id == value)
                {
                    return Err(t::name_taken(&value));
                }
                if let Some(tp) = wf.topics.get_mut(ti) {
                    tp.id = value;
                }
            }
            WfTarget::TopicLabel => {
                if let Some(tp) = self.draft_mut(cx).topics.get_mut(ti) {
                    tp.label = value;
                }
            }
            WfTarget::TopicPattern => {
                // Kept even when it does not parse (the row says why in red):
                // refusing would lose what was typed.
                if let Some(tp) = self.draft_mut(cx).topics.get_mut(ti) {
                    tp.pattern = value;
                }
            }
            WfTarget::TopicMore => {
                if let Some(tp) = self.draft_mut(cx).topics.get_mut(ti) {
                    tp.patterns = parse_list(&value);
                }
            }
            WfTarget::TopicRegex => {
                if let Some(tp) = self.draft_mut(cx).topics.get_mut(ti) {
                    tp.regex = opt(&value);
                }
            }
            WfTarget::FinishTag => {
                if let Some(x) = self
                    .draft_mut(cx)
                    .topics
                    .get_mut(ti)
                    .and_then(|tp| tp.finish.get_mut(fi))
                {
                    x.tag = opt(&value);
                }
            }
            WfTarget::IssueTitle => {
                self.draft_mut(cx)
                    .issue_flow
                    .get_or_insert_with(IssueFlow::default)
                    .issue_title = opt(&value);
            }
            WfTarget::IssueLabels => {
                self.draft_mut(cx)
                    .issue_flow
                    .get_or_insert_with(IssueFlow::default)
                    .issue_labels = parse_list(&value);
            }
            WfTarget::IssueBranch => {
                self.draft_mut(cx)
                    .issue_flow
                    .get_or_insert_with(IssueFlow::default)
                    .branch_from_issue = opt(&value);
            }
            WfTarget::IssueWaitFor => {
                self.draft_mut(cx)
                    .issue_flow
                    .get_or_insert_with(IssueFlow::default)
                    .wait_for = opt(&value);
            }
            _ => {}
        }
        Ok(())
    }

    /// A button of the page. The two Save buttons only say what to write
    /// ([`ButtonOutcome`]); the rest is done here.
    pub fn button(&mut self, cx: &WfCtx, button: WfButton) -> ButtonOutcome {
        self.touch();
        match button {
            WfButton::Detect => {
                let found = detect(cx.branches);
                self.notice = Some(if cx.branches.is_empty() {
                    t::DETECT_NO_BRANCHES.get().to_string()
                } else {
                    t::detect_done(cx.branches.len() as u64)
                });
                self.detections = Some(found);
            }
            WfButton::UseDetected => {
                if let Some(best) = self.detections.as_ref().and_then(|d| d.first().cloned()) {
                    *self.draft_mut(cx) = best.workflow();
                    self.select_general();
                    self.notice = Some(t::NOT_SAVED.get().to_string());
                }
            }
            WfButton::Import => {
                if let Some(import) = cx.imports.first().cloned() {
                    *self.draft_mut(cx) = import.workflow;
                    self.select_general();
                    self.notice = Some(t::NOT_SAVED.get().to_string());
                }
            }
            WfButton::SaveShared => return ButtonOutcome::SaveShared,
            WfButton::SaveMine => return ButtonOutcome::SaveMine,
            WfButton::Discard => {
                self.reload();
                self.notice = Some(t::DISCARDED.get().to_string());
            }
        }
        ButtonOutcome::Done
    }

    // -- saving -----------------------------------------------------------

    /// Writes the draft to the shared file. `Ok` is the status line; the
    /// caller then drops this user's override (the file now contains it, so
    /// it cannot shadow a teammate's later edit) with `set_override(None)`
    /// and calls [`WorkflowDraft::reload`]. `Err` is the message to show.
    pub fn save_shared(&self, cx: &WfCtx) -> Result<String, String> {
        let path = workflow_path_for(cx.repo_root, cx.state_dir);
        match save_shared(&path, self.draft(cx), true) {
            Ok(_) => Ok(t::saved_shared(path.display())),
            Err(err) => Err(t::save_failed(err)),
        }
    }

    /// What "Only for me" stores in the repository state: the difference from
    /// the shared file (`None`: nothing differs, drop the override).
    pub fn mine_override(&self, cx: &WfCtx) -> Option<WorkflowOverride> {
        let shared = self.shared(cx).cloned().unwrap_or_default();
        let ovr = override_from(&shared, self.draft(cx));
        (!ovr.is_empty()).then_some(ovr)
    }

    /// The status line after "Only for me" was written.
    pub fn saved_mine_text() -> String {
        t::SAVED_MINE.get().to_string()
    }
}

/// The multi-line hook editor's plain state: which hook, and the text being
/// typed (the frontend's text widget edits `text` in place).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookEdit {
    pub target: WfTarget,
    pub text: String,
}

impl HookEdit {
    /// Opens the editor of a hook row on the draft's current commands
    /// (`None`: the row is not a hook).
    pub fn open(wf: &Workflow, target: WfTarget) -> Option<Self> {
        let text = match target {
            WfTarget::HookAfterStart => wf.hooks.after_start.join("\n"),
            WfTarget::HookBeforeFinish => wf.hooks.before_finish.join("\n"),
            _ => return None,
        };
        Some(Self { target, text })
    }

    /// The editor's title.
    pub fn title(&self) -> &'static str {
        match self.target {
            WfTarget::HookAfterStart => t::HOOK_AFTER_START.get(),
            _ => t::HOOK_BEFORE_FINISH.get(),
        }
    }

    /// The commands the text holds: one per non-empty trimmed line.
    pub fn lines(&self) -> Vec<String> {
        self.text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect()
    }

    /// Writes the commands into the hooks.
    pub fn apply(&self, hooks: &mut Hooks) {
        let lines = self.lines();
        match self.target {
            WfTarget::HookAfterStart => hooks.after_start = lines,
            WfTarget::HookBeforeFinish => hooks.before_finish = lines,
            _ => {}
        }
    }
}

impl WorkflowDraft {
    /// Applies a finished hook editor to the draft.
    pub fn apply_hook_edit(&mut self, cx: &WfCtx, edit: &HookEdit) {
        self.touch();
        edit.apply(&mut self.draft_mut(cx).hooks);
    }
}
