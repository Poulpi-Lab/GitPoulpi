//! The Sequences page: the user's named action sequences (`[[sequences]]` of `config.toml`, the
//! repository's `sequences.toml`) edited in Settings, every change written at once. One master-detail
//! page with two faces over the same list: the sequences (name, id, description, scope, shortcut,
//! steps) and, after "Edit steps", the steps of the selected sequence (pause, one row per option).
//!
//! What the page lists and how a gesture changes a definition is `gitpoulpi_app::settings::sequences`;
//! the files are written by its `write` module. The desktop adds the selection, the step picker, the
//! shortcut capture (`capture.rs`) and the trust of the repository's own file around an edit.

use std::path::{Path, PathBuf};

use gitpoulpi_app::keymap::{self, Action as KeyAction};
use gitpoulpi_app::sequences as registry;
use gitpoulpi_app::settings::lists::ListOp;
use gitpoulpi_app::settings::sequences::{
    self as shared, pause_modes, SeqButton, SeqCtx, SeqTarget, SCOPES,
};
use gitpoulpi_config::sequences::{
    self as seqs, OptionKind, Scope, SequenceDef, StepKind, StepSpec, KEYBINDINGS_CONTEXT,
    STEP_VOCABULARY,
};
use gitpoulpi_config::Config;
use gitpoulpi_i18n::msg::{settings_screen as screen, settings_sequences as t};
use gitpoulpi_session::{inspect_repo_sequences, RepoState, SequencesTrust};
use gpui_kit::{Context, Window};

use super::edit::Edit;
use super::lists::{Built, ListKind, ListPane};
use super::model::{Extras, Item};
use super::view::SettingsView;
use crate::commands::keys::INSTALL_ID;
use crate::commands::picker::{self, PickRow, Provider};
use crate::commands::status::Notice;
use crate::prefs::PrefsStore;

/// The selection of the page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeqState {
    pub index: usize,
    pub step: usize,
    /// The steps face is in front.
    pub in_steps: bool,
}

/// The shortcut of a sequence as shown (empty: none, or it has no slot yet).
pub fn chord_of(id: &str) -> String {
    registry::slot_of(id)
        .map(|slot| keymap::current().shown(KeyAction::Sequence(slot)))
        .unwrap_or_default()
}

/// The repository folder when the active tab is one (a repository sequence needs it).
fn repo_dir(extras: &Extras) -> Option<PathBuf> {
    extras
        .repo
        .as_ref()
        .map(|s| s.root.clone())
        .filter(|r| r.join(".git").exists())
}

/// Every sequence the page lists: this installation's, the shared ones, then the repository's.
pub fn entries(config: &Config, repo: Option<&Path>) -> Vec<SequenceDef> {
    let mut out: Vec<SequenceDef> = seqs::visible_sequences(config, INSTALL_ID, None)
        .into_iter()
        .map(|(d, _)| d)
        .collect();
    if let Some(root) = repo {
        out.extend(seqs::peek_repo_sequences(root).unwrap_or_default());
    }
    out
}

fn with_ctx<R>(
    extras: &Extras,
    config: &Config,
    build: impl FnOnce(&SeqCtx<'_>, &[SequenceDef]) -> R,
) -> R {
    let entries = entries(config, repo_dir(extras).as_deref());
    let at = extras.seq.index.min(entries.len().saturating_sub(1));
    let repo_untrusted = entries
        .get(at)
        .is_some_and(|d| registry::slot_of(&d.id).is_none());
    let labels: Vec<String> = super::lists::editor_list(
        gitpoulpi_app::settings::lists::editors::EditorsPage::OpenIn,
        config,
    )
    .into_iter()
    .map(|e| e.label)
    .collect();
    let remotes = extras
        .repo
        .as_ref()
        .map(|s| s.remotes.clone())
        .unwrap_or_default();
    let chord = |id: &str| chord_of(id);
    let cx = SeqCtx {
        entries: &entries,
        index: extras.seq.index,
        in_steps: extras.seq.in_steps && !entries.is_empty(),
        step: extras.seq.step,
        ai_offered: cfg!(feature = "ai") && config.ai.enabled,
        chord_of: &chord,
        repo_untrusted,
        remote_names: &remotes,
        ai_profiles: &config.ai.profiles,
        open_in_labels: &labels,
    };
    build(&cx, &entries)
}

/// The page: the list of the face in front and the rows of the selected sequence or step.
pub fn build(extras: &Extras, config: &Config) -> Built {
    with_ctx(extras, config, |cx, entries| {
        let in_steps = cx.in_steps;
        let selected = if in_steps {
            let steps = cx.current().map_or(0, |d| d.steps.len());
            extras.seq.step.min(steps.saturating_sub(1))
        } else {
            extras.seq.index.min(entries.len().saturating_sub(1))
        };
        Built {
            general: Vec::new(),
            pane: ListPane {
                kind: ListKind::Sequences,
                spec: shared::list_spec(cx),
                selected,
                presets: Vec::new(),
            },
            detail: shared::detail_rows(cx),
        }
    })
}

fn state_file(root: &Path) -> PathBuf {
    gitpoulpi_link::repo_state_path::repo_state_path(root)
}

/// The user's own edit of the repository's file may count as trusted when it was trusted (or there was
/// nothing to trust) before they wrote; a file other people wrote stays untrusted whatever is added.
fn trusted_before_edit(root: &Path, state: &Path) -> bool {
    let st = RepoState::load(state).unwrap_or_default();
    matches!(
        inspect_repo_sequences(root, &st).trust,
        SequencesTrust::Trusted | SequencesTrust::None
    )
}

fn retrust_after_edit(root: &Path, state: &Path, was_trusted: bool) {
    if !was_trusted {
        return;
    }
    let mut st = RepoState::load(state).unwrap_or_default();
    let seen = inspect_repo_sequences(root, &st);
    if seen.defs.is_empty() {
        return;
    }
    st.trust_sequences(
        &seen.hash,
        seen.defs.iter().map(|d| d.id.clone()).collect(),
        gitpoulpi_session::now_seconds(),
    );
    let _ = st.save(state);
}

impl SettingsView {
    pub(super) fn seq_config(&self, cx: &Context<Self>) -> Config {
        PrefsStore::get(cx).common().clone()
    }

    pub(super) fn seq_entries(&self, cx: &Context<Self>) -> Vec<SequenceDef> {
        entries(&self.seq_config(cx), repo_dir(&self.extras).as_deref())
    }

    /// The selected sequence.
    pub fn seq_cur(&self, cx: &Context<Self>) -> Option<SequenceDef> {
        let entries = self.seq_entries(cx);
        let at = self.extras.seq.index.min(entries.len().saturating_sub(1));
        entries.into_iter().nth(at)
    }

    /// Selects item `index` of the face in front.
    pub(super) fn sequence_select(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.extras.seq.in_steps {
            self.extras.seq.step = index;
        } else {
            self.extras.seq.index = index;
            self.extras.seq.step = 0;
        }
        self.rebuild(cx);
    }

    /// Whether the steps face is in front.
    pub fn in_steps(&self) -> bool {
        self.extras.seq.in_steps
    }

    /// Back from the steps face to the sequences.
    pub fn close_steps(&mut self, cx: &mut Context<Self>) {
        if self.extras.seq.in_steps {
            self.extras.seq.in_steps = false;
            self.rebuild(cx);
            self.focus_list_line(cx);
        }
    }

    fn select_sequence_id(&mut self, id: &str, cx: &Context<Self>) {
        if let Some(at) = self.seq_entries(cx).iter().position(|d| d.id == id) {
            self.extras.seq.index = at;
            self.extras.seq.step = 0;
        }
    }

    /// Writes `new` where its scope says, replacing `old` (renamed or moved to the other storage), and
    /// moves the shortcut with a renamed id. The selection follows the sequence.
    pub(super) fn seq_commit(
        &mut self,
        old: Option<&SequenceDef>,
        mut new: SequenceDef,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let repo = repo_dir(&self.extras);
        let state = repo.as_deref().map(state_file);
        let was = repo
            .as_deref()
            .zip(state.as_deref())
            .map(|(r, s)| trusted_before_edit(r, s));
        // The shortcut of the desktop lives in `desktop.toml`: it follows a renamed id too.
        let moved_chords = old
            .filter(|o| o.id != new.id)
            .map(|o| {
                (
                    o.id.clone(),
                    PrefsStore::get(cx)
                        .desktop()
                        .keybindings
                        .get(KEYBINDINGS_CONTEXT, &o.id)
                        .map(<[String]>::to_vec)
                        .unwrap_or_default(),
                )
            })
            .filter(|(_, chords)| !chords.is_empty());
        let mut failure = None;
        PrefsStore::write_config_file(cx, |path| {
            let wcx = shared::write::WriteCtx {
                config_file: path,
                repo: repo.as_deref(),
                install_id: INSTALL_ID,
            };
            if let Err(why) = shared::write::commit(&wcx, old, &mut new) {
                failure = Some(why);
            }
            Ok(())
        })?;
        if let Some(why) = failure {
            return Err(why);
        }
        if let (Some((old_id, chords)), true) = (moved_chords, new.scope != Scope::Repo) {
            PrefsStore::reset_keybinding(cx, KEYBINDINGS_CONTEXT, &old_id)?;
            PrefsStore::set_keybinding(cx, KEYBINDINGS_CONTEXT, &new.id, &chords)?;
        }
        if let (Some(r), Some(s), Some(was)) = (repo.as_deref(), state.as_deref(), was) {
            retrust_after_edit(r, s, was);
        }
        self.select_sequence_id(&new.id, cx);
        self.rebuild(cx);
        Ok(())
    }

    /// Edits the selected sequence and writes it.
    fn seq_edit(
        &mut self,
        edit: impl FnOnce(&mut SequenceDef),
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let Some(old) = self.seq_cur(cx) else {
            return Ok(());
        };
        let mut new = old.clone();
        edit(&mut new);
        if new == old {
            return Ok(());
        }
        self.seq_commit(Some(&old), new, cx)
    }

    /// Edits the selected step (with its vocabulary entry) and writes it.
    fn seq_edit_step(
        &mut self,
        edit: impl FnOnce(&mut StepSpec, Option<&'static StepKind>),
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let at = self.extras.seq.step;
        self.seq_edit(
            |d| {
                if let Some(step) = d.steps.get_mut(at) {
                    let vocab = seqs::step_kind(&step.run);
                    edit(step, vocab);
                }
            },
            cx,
        )
    }

    fn seq_set_option(
        &mut self,
        i: usize,
        value: Option<toml::Value>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        self.seq_edit_step(
            |step, vocab| {
                let Some(spec) = vocab.and_then(|k| k.options.get(i)) else {
                    return;
                };
                match value {
                    Some(v) => {
                        step.options.insert(spec.key.to_string(), v);
                    }
                    None => {
                        step.options.remove(spec.key);
                    }
                }
            },
            cx,
        )
    }

    /// An edit of a row of the page.
    pub(super) fn edit_sequence(
        &mut self,
        target: SeqTarget,
        item: &Item,
        edit: &Edit,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        match (target, edit) {
            (SeqTarget::Name, Edit::Text(v)) => {
                let value = v.trim().to_string();
                self.seq_edit(|d| d.name = value, cx)
            }
            (SeqTarget::Description, Edit::Text(v)) => {
                let value = v.trim().to_string();
                self.seq_edit(
                    |d| d.description = Some(value).filter(|v| !v.is_empty()),
                    cx,
                )
            }
            (SeqTarget::Id, Edit::Text(v)) => {
                let value = v.trim().to_string();
                let Some(cur) = self.seq_cur(cx) else {
                    return Ok(());
                };
                if value == cur.id {
                    return Ok(());
                }
                if !seqs::is_valid_id(&value) {
                    return Err(t::id_invalid(value));
                }
                if self.seq_entries(cx).iter().any(|d| d.id == value) {
                    return Err(t::id_taken(value));
                }
                self.seq_edit(|d| d.id = value, cx)
            }
            (SeqTarget::Scope, Edit::Index(next)) => {
                let Some(scope) = SCOPES.get(*next).copied() else {
                    return Ok(());
                };
                if scope == Scope::Repo && repo_dir(&self.extras).is_none() {
                    return Err(t::NO_REPO.get().into());
                }
                self.seq_edit(|d| d.scope = scope, cx)
            }
            (SeqTarget::Pause, Edit::Index(next)) => {
                let next = *next;
                self.seq_edit_step(
                    |step, vocab| {
                        if let Some(mode) = pause_modes(vocab).get(next) {
                            step.pause = *mode;
                        }
                    },
                    cx,
                )
            }
            (SeqTarget::Option(i), Edit::Text(v)) => {
                let value = v.trim();
                self.seq_set_option(i, (!value.is_empty()).then(|| value.into()), cx)
            }
            (SeqTarget::Option(i), Edit::Toggle(on)) => {
                self.seq_set_option(i, on.then_some(toml::Value::Boolean(true)), cx)
            }
            (SeqTarget::Option(i), Edit::Index(next)) => {
                let Some(cur) = self.seq_cur(cx) else {
                    return Ok(());
                };
                let choices = cur
                    .steps
                    .get(self.extras.seq.step)
                    .and_then(|s| seqs::step_kind(&s.run))
                    .and_then(|k| k.options.get(i))
                    .and_then(|spec| match spec.kind {
                        OptionKind::Choice(choices) => Some(choices),
                        _ => None,
                    });
                let value = choices
                    .and_then(|c| next.checked_sub(1).and_then(|n| c.get(n)))
                    .map(|c| toml::Value::String((*c).to_string()));
                let _ = item;
                self.seq_set_option(i, value, cx)
            }
            _ => Ok(()),
        }
    }

    /// A list gesture of the face in front. `Ok(Some(text))` is a status line.
    pub(super) fn sequence_op(
        &mut self,
        op: &ListOp,
        cx: &mut Context<Self>,
    ) -> Result<Option<&'static str>, String> {
        if self.extras.seq.in_steps {
            let Some(mut probe) = self.seq_cur(cx) else {
                return Ok(None);
            };
            let Some(selected) = shared::apply_steps_op(&mut probe, op) else {
                return Ok(None);
            };
            self.seq_edit(|d| *d = probe, cx)?;
            self.extras.seq.step = selected;
            self.rebuild(cx);
            return Ok(Some(t::SAVED.get()));
        }
        let entries = self.seq_entries(cx);
        let len = entries.len();
        match *op {
            ListOp::Add(Some(pick)) => {
                let Some(def) = shared::new_sequence(pick, &entries) else {
                    return Ok(None);
                };
                let id = def.id.clone();
                self.seq_commit(None, def, cx)?;
                self.select_sequence_id(&id, cx);
            }
            ListOp::Duplicate(i) if i < len => {
                let Some(copy) = shared::duplicate(&entries, i) else {
                    return Ok(None);
                };
                let id = copy.id.clone();
                self.seq_commit(None, copy, cx)?;
                self.select_sequence_id(&id, cx);
            }
            ListOp::Remove(i) if i < len => self.seq_remove(&entries[i], cx)?,
            ListOp::Move { from, to } if from < len && to < len => {
                // Moves stay inside a group.
                let Some((installation_ids, repo_ids)) = shared::reorder_ids(&entries, from, to)
                else {
                    return Ok(None);
                };
                let repo = repo_dir(&self.extras);
                let mut failure = None;
                PrefsStore::write_config_file(cx, |path| {
                    let wcx = shared::write::WriteCtx {
                        config_file: path,
                        repo: repo.as_deref(),
                        install_id: INSTALL_ID,
                    };
                    if let Err(why) = shared::write::reorder(&wcx, &installation_ids, &repo_ids) {
                        failure = Some(why);
                    }
                    Ok(())
                })?;
                if let Some(why) = failure {
                    return Err(why);
                }
                self.extras.seq.index = to;
            }
            _ => return Ok(None),
        }
        self.rebuild(cx);
        Ok(Some(t::SAVED.get()))
    }

    fn seq_remove(&mut self, def: &SequenceDef, cx: &mut Context<Self>) -> Result<(), String> {
        let repo = repo_dir(&self.extras);
        let state = repo.as_deref().map(state_file);
        let was = repo
            .as_deref()
            .zip(state.as_deref())
            .map(|(r, s)| trusted_before_edit(r, s));
        let mut failure = None;
        PrefsStore::write_config_file(cx, |path| {
            let wcx = shared::write::WriteCtx {
                config_file: path,
                repo: repo.as_deref(),
                install_id: INSTALL_ID,
            };
            if let Err(why) = shared::write::remove(&wcx, def) {
                failure = Some(why);
            }
            Ok(())
        })?;
        if let Some(why) = failure {
            return Err(why);
        }
        // The desktop's own key of the removed sequence goes with it.
        let _ = PrefsStore::reset_keybinding(cx, KEYBINDINGS_CONTEXT, &def.id);
        if let (Some(r), Some(s), Some(was)) = (repo.as_deref(), state.as_deref(), was) {
            retrust_after_edit(r, s, was);
        }
        let len = self.seq_entries(cx).len();
        self.extras.seq.index = self.extras.seq.index.min(len.saturating_sub(1));
        Ok(())
    }

    /// A button of the page.
    pub(super) fn press_sequence(
        &mut self,
        button: SeqButton,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match button {
            SeqButton::EditSteps => {
                self.extras.seq.in_steps = true;
                self.extras.seq.step = 0;
                self.rebuild(cx);
                self.focus_list_line(cx);
            }
            SeqButton::CloseSteps => self.close_steps(cx),
            SeqButton::Shortcut => self.open_shortcut(window, cx),
            SeqButton::ClearShortcut => {
                let Some(cur) = self.seq_cur(cx) else { return };
                let result = PrefsStore::set_keybinding(cx, KEYBINDINGS_CONTEXT, &cur.id, &[]);
                self.finished(result, cx);
                self.rebuild(cx);
            }
            SeqButton::RunNow => self.run_selected(window, cx),
            #[cfg(feature = "ai")]
            SeqButton::EditWithAi => self.sequence_ai_edit(window, cx),
            #[cfg(not(feature = "ai"))]
            SeqButton::EditWithAi => self.say(
                Notice::error(crate::strings::not_available_yet(t::EDIT_AI.get())),
                cx,
            ),
        }
    }

    /// "Run now": the selected sequence runs through the shared sequence machine
    /// (`crate::sequence_run`). Settings closes first, since the run waits for a window with no dialog
    /// over it; a repository's sequence nobody trusted yet is refused with the reason.
    fn run_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cur) = self.seq_cur(cx) else { return };
        if let Some(problem) = seqs::validate(&cur).into_iter().next() {
            return self.say(Notice::error(t::cannot_run(problem.reason)), cx);
        }
        if registry::slot_of(&cur.id).is_none() {
            return self.say(Notice::error(t::SHORTCUT_REPO_UNTRUSTED_HELP.get()), cx);
        }
        match crate::sequence_run::start_def(&cur, window, cx) {
            Ok(()) => window.defer(cx, |window, cx| super::close(window, cx)),
            Err(why) => self.say(Notice::error(why), cx),
        }
    }

    /// The capture of the selected sequence's shortcut.
    fn open_shortcut(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cur) = self.seq_cur(cx) else { return };
        let Some(slot) = registry::slot_of(&cur.id) else {
            self.say(Notice::error(t::SHORTCUT_REPO_UNTRUSTED_HELP.get()), cx);
            return;
        };
        let me = cx.entity().downgrade();
        super::capture::open(
            KeyAction::Sequence(slot),
            window,
            cx,
            Box::new(move |result, cx| {
                let _ = me.update(cx, |v, cx| {
                    match result {
                        Ok(_) => v.say(Notice::info(t::SAVED.get()), cx),
                        Err(why) => v.say(Notice::error(why), cx),
                    }
                    v.rebuild(cx);
                });
            }),
        );
    }

    /// The "Add a step" picker: every command a sequence may run, a step this build cannot run listed
    /// with the reason and refused.
    pub(super) fn pick_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gitpoulpi_app::palette::catalog::PALETTE_COMMANDS;
        let ai_on = self.seq_config(cx).ai.enabled;
        let me = cx.entity().downgrade();
        let rows: Vec<PickRow> = STEP_VOCABULARY
            .iter()
            .map(|kind| {
                let entry = PALETTE_COMMANDS
                    .iter()
                    .find(|e| gitpoulpi_app::palette::bindings::command_id(&e.command) == kind.id);
                let why = if kind.pending {
                    Some(t::PICKER_UNAVAILABLE_PENDING.get())
                } else {
                    match entry {
                        None => Some(t::PICKER_UNKNOWN.get()),
                        Some(e) if !gitpoulpi_app::features::offered(e.requires) => {
                            Some(t::PICKER_UNAVAILABLE_BUILD.get())
                        }
                        Some(e) if e.command.is_ai() && !ai_on => {
                            Some(t::PICKER_UNAVAILABLE_AI.get())
                        }
                        Some(_) => None,
                    }
                };
                let label =
                    entry.map_or_else(|| kind.id.to_string(), |e| e.display_label().into_owned());
                let mut row = crate::commands::palette::pick(
                    label,
                    why.unwrap_or_default().to_string(),
                    |_| {},
                );
                let (me, id) = (me.clone(), kind.id);
                row.run = std::rc::Rc::new(move |_, cx| {
                    if why.is_some() {
                        return;
                    }
                    let _ = me.update(cx, |v, cx| v.add_step(id, cx));
                });
                row
            })
            .collect();
        let provider: Provider = std::rc::Rc::new(move |query, _| {
            crate::commands::palette::filtered(rows.clone(), query)
        });
        let title = t::PICKER_TITLE.get().to_string();
        picker::open(
            window,
            cx,
            crate::commands::palette::simple_texts(&title, screen::SEARCH_PLACEHOLDER.get()),
            provider,
        );
    }

    /// The picker chose `id`: the step is appended and selected.
    pub fn add_step(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let Some(cur) = self.seq_cur(cx) else { return };
        let at = cur.steps.len();
        let result = self.seq_edit(|d| d.steps.push(StepSpec::new(id)), cx);
        if result.is_ok() {
            self.extras.seq.step = at;
            self.rebuild(cx);
        }
        self.finished(result, cx);
    }
}
